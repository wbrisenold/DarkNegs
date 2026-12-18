//! The engine's processes: `spektrafilm-native` for previews and Save
//! Preview, `spektrafilm-f64` / `spektrafilm` for exports. Mirrors
//! `Engine.swift`. Every process joins the app's job object, so Windows kills
//! them if Negs dies; pipe I/O runs on worker threads, never the UI thread.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::platform::{self, Job};

pub const STOPPED: &str = "The image engine stopped unexpectedly. Open the image again to retry.";

#[cfg(windows)]
const HELPER_EXE: &str = "spektrafilm-native.exe";
#[cfg(not(windows))]
const HELPER_EXE: &str = "spektrafilm-native";

#[cfg(windows)]
const EXPORTER_EXE: &str = "spektrafilm-f64.exe";
#[cfg(not(windows))]
const EXPORTER_EXE: &str = "spektrafilm-f64";

#[cfg(windows)]
const FAST_EXPORTER_EXE: &str = "spektrafilm.exe";
#[cfg(not(windows))]
const FAST_EXPORTER_EXE: &str = "spektrafilm";

#[derive(Clone, Debug)]
pub struct EnginePaths {
    pub helper: PathBuf,
    /// The reference exporter, `spektrafilm-f64`. The app starts without it;
    /// only a Reference export then fails.
    pub exporter: Option<PathBuf>,
    pub data: PathBuf,
    /// The f32 command-line tool `spektrafilm`, for Fast (GPU) export. The
    /// app still starts without it; only a fast export then fails.
    pub fast_exporter: Option<PathBuf>,
}

impl EnginePaths {
    /// Each tool comes from its environment override, else next to the app's
    /// executable, else `target\release` under `SPEKTRAFILM_ROOT` (default:
    /// the working directory, then the checkout the app was built in).
    pub fn locate() -> Result<Self> {
        let exe_dir = std::env::current_exe()?.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut roots: Vec<PathBuf> = vec![];
        if let Some(root) = std::env::var_os("SPEKTRAFILM_ROOT") {
            roots.push(root.into());
        } else {
            roots.push(std::env::current_dir()?);
            // windows\target\release\Negs.exe in a checkout.
            if let Some(checkout) = exe_dir.ancestors().find(|d| d.join("data").join("profiles").is_dir()) {
                roots.push(checkout.to_path_buf());
            }
        }
        let find = |name: &str, override_var: &str, executable: bool| -> Result<PathBuf> {
            if let Some(path) = std::env::var_os(override_var) {
                return Ok(path.into());
            }
            let mut candidates = vec![exe_dir.join(name)];
            for root in &roots {
                if executable && name == FAST_EXPORTER_EXE {
                    candidates.push(root.join("scripts").join("negs-export-bridge"));
                }
                candidates.push(if executable { root.join("target").join("release").join(name) } else { root.join(name) });
            }
            candidates.into_iter().find(|p| p.exists()).ok_or_else(|| {
                anyhow!("Missing {override_var}. Install Negs again, or set SPEKTRAFILM_ROOT to your checkout.")
            })
        };
        Ok(Self {
            helper: find(HELPER_EXE, "SPEKTRAFILM_NATIVE_HELPER", true)?,
            exporter: find(EXPORTER_EXE, "SPEKTRAFILM_F64_CLI", true).ok(),
            data: find("data", "SPEKTRAFILM_DATA_DIR", false)?,
            fast_exporter: find(FAST_EXPORTER_EXE, "SPEKTRAFILM_F32_CLI", true).ok(),
        })
    }
}

fn unique_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{:x}-{:x}-{:x}", std::process::id(), nanos, COUNTER.fetch_add(1, Ordering::Relaxed))
}

/// Poisoned lock still holds usable state; recover instead of panic.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Temporary files live in per-launch folders under `%TEMP%\Negs`, each beside
/// a lock file held open (and not shared for writing or deletion) while the
/// folder is in use. A folder whose lock opens was left by a crash; making a
/// new folder removes those, with the export staging files they recorded.
/// The job object already killed their processes.
pub struct ScratchSpace {
    pub directory: PathBuf,
    lock_path: PathBuf,
    lock: Mutex<Option<std::fs::File>>,
}

impl ScratchSpace {
    pub fn new() -> Result<Self> {
        let root = std::env::temp_dir().join("Negs");
        Self::in_root(&root)
    }

    pub fn in_root(root: &Path) -> Result<Self> {
        std::fs::create_dir_all(root).context("Could not create temporary files")?;
        Self::sweep(root);
        let id = unique_id();
        let lock_path = root.join(format!("{id}.lock"));
        let lock = platform::open_exclusive_lock(&lock_path, true).context("Could not create temporary files")?;
        let directory = root.join(&id);
        std::fs::create_dir(&directory).context("Could not create temporary files")?;
        Ok(Self { directory, lock_path, lock: Mutex::new(Some(lock)) })
    }

    /// Deletes the folder. The engine calls this when it stops.
    pub fn remove(&self) {
        if lock(&self.lock).take().is_some() {
            if remove_scratch_folder("scratch_cleanup", &self.directory) {
                remove_lock_file("scratch_cleanup", &self.lock_path);
            }
        }
    }

    fn sweep(root: &Path) {
        let entries = match std::fs::read_dir(root) {
            Ok(entries) => entries,
            Err(error) => {
                trace_error("scratch_sweep", root, &error);
                return;
            }
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("lock") {
                continue;
            }
            // Opening exclusively fails while its launch still holds it.
            let Ok(file) = platform::open_exclusive_lock(&path, false) else { continue };
            let folder = path.with_extension("");
            ExportRecord::abandon(&folder);
            let removed = remove_scratch_folder("scratch_sweep", &folder);
            drop(file);
            if removed {
                remove_lock_file("scratch_sweep", &path);
            }
        }
    }
}

impl Drop for ScratchSpace {
    fn drop(&mut self) {
        self.remove();
    }
}

/// Writes a cleanup failure to the trace instead of dropping it.
fn trace_error(event: &str, path: &Path, error: &std::io::Error) {
    crate::trace::event(event, || json!({"path": path, "error": error.to_string()}));
}

/// Removes a scratch folder. False when it stays (kept lock retries next launch).
fn remove_scratch_folder(event: &str, folder: &Path) -> bool {
    match std::fs::remove_dir_all(folder) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => {
            trace_error(event, folder, &error);
            false
        }
    }
}

fn remove_lock_file(event: &str, path: &Path) {
    if let Err(error) = std::fs::remove_file(path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        trace_error(event, path, &error);
    }
}

/// What an export puts outside its scratch folder: the staging file beside
/// the destination. Recorded so a crash can be cleaned up.
#[derive(Serialize, Deserialize)]
struct ExportRecord {
    staging: PathBuf,
}

impl ExportRecord {
    const FILE: &'static str = "export.json";

    fn abandon(folder: &Path) {
        let jobs = match std::fs::read_dir(folder) {
            Ok(jobs) => jobs,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => {
                trace_error("scratch_abandon", folder, &error);
                return;
            }
        };
        for job in jobs.flatten() {
            let path = job.path().join(Self::FILE);
            let data = match std::fs::read(&path) {
                Ok(data) => data,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    trace_error("scratch_abandon", &path, &error);
                    continue;
                }
            };
            let Ok(record) = serde_json::from_slice::<ExportRecord>(&data) else { continue };
            if record.staging.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(".negs-")) {
                if let Err(error) = std::fs::remove_file(&record.staging)
                    && error.kind() != std::io::ErrorKind::NotFound
                {
                    trace_error("scratch_abandon", &record.staging, &error);
                }
            }
        }
    }
}

type Reply = Box<dyn FnOnce(Result<(u64, Value)>) + Send>;

enum Message {
    Request { command: Value, timeout: Duration, reply: Reply },
    Stop,
}

struct Helper {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

/// The helper's JSON-lines protocol on a worker thread. One request at a
/// time, in order; each has a timeout, and a helper that dies or hangs is
/// replaced by the next request.
pub struct EngineClient {
    #[cfg(test)]
    pub paths: EnginePaths,
    pub scratch: Arc<ScratchSpace>,
    sender: Sender<Message>,
    child: Arc<Mutex<Option<u32>>>,
    stopped: Arc<AtomicBool>,
    /// How many helper processes the worker has started. A new helper keeps
    /// nothing of the last one, such as its last render (`Model::render`'s
    /// reuse key).
    epoch: Arc<AtomicU64>,
    /// Tests only: requests whose reply hasn't run yet, and every command
    /// in the order it went to the helper (with its `id`).
    #[cfg(test)]
    pub inflight: Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(test)]
    pub commands: Arc<Mutex<Vec<Value>>>,
}

impl EngineClient {
    pub fn start(paths: EnginePaths) -> Result<Self> {
        Self::start_at(paths, false)
    }

    /// A helper for work nobody waits on (the strip's and grid's
    /// thumbnails), below the photograph's own on the CPU and the GPU, as
    /// the Mac runs them at utility QoS: a flight's or a scroll's frames
    /// aren't held behind its develop.
    pub fn start_background(paths: EnginePaths) -> Result<Self> {
        Self::start_at(paths, true)
    }

    fn start_at(paths: EnginePaths, background: bool) -> Result<Self> {
        let scratch = Arc::new(ScratchSpace::new()?);
        let (sender, receiver) = mpsc::channel::<Message>();
        let child = Arc::new(Mutex::new(None));
        let stopped = Arc::new(AtomicBool::new(false));
        let epoch = Arc::new(AtomicU64::new(0));
        #[cfg(test)]
        let commands = Arc::new(Mutex::new(Vec::new()));
        let worker = Worker {
            paths: paths.clone(),
            scratch: scratch.clone(),
            helper: None,
            sequence: 0,
            pid: child.clone(),
            epoch: epoch.clone(),
            background,
            lowered: 0,
            #[cfg(test)]
            commands: commands.clone(),
        };
        std::thread::Builder::new().name("engine".into()).spawn(move || worker.run(receiver))?;
        Ok(Self {
            #[cfg(test)]
            paths,
            scratch,
            sender,
            child,
            stopped,
            epoch,
            #[cfg(test)]
            inflight: Arc::default(),
            #[cfg(test)]
            commands,
        })
    }

    /// Sends `command`; `reply` runs on the worker thread with the request's
    /// id and result.
    pub fn request(&self, command: Value, timeout: Duration, reply: impl FnOnce(Result<(u64, Value)>) + Send + 'static) {
        if self.stopped.load(Ordering::Relaxed) {
            return;
        }
        #[cfg(test)]
        let reply = {
            let inflight = self.inflight.clone();
            inflight.fetch_add(1, Ordering::SeqCst);
            move |result| {
                reply(result);
                inflight.fetch_sub(1, Ordering::SeqCst);
            }
        };
        #[cfg(test)]
        if self.sender.send(Message::Request { command, timeout, reply: Box::new(reply) }).is_err() {
            self.inflight.fetch_sub(1, Ordering::SeqCst);
        }
        #[cfg(not(test))]
        let _ = self.sender.send(Message::Request { command, timeout, reply: Box::new(reply) });
    }

    pub fn directory(&self) -> &Path {
        &self.scratch.directory
    }

    /// The helper process that answers the next request, counted from 1. The
    /// worker starts a new one lazily, at the next request after the last
    /// one exited or was closed (a crash, a timeout), so such a helper counts
    /// as the next epoch already. A reply callback reads the epoch of the
    /// helper that answered: the worker sends nothing else between a request
    /// and its reply.
    pub fn helper_epoch(&self) -> u64 {
        let epoch = self.epoch.load(Ordering::SeqCst);
        let running = (*lock(&self.child)).is_some_and(pid_running);
        if running { epoch } else { epoch + 1 }
    }

    /// A helper process runs now (a request wouldn't start one).
    pub fn helper_running(&self) -> bool {
        (*lock(&self.child)).is_some_and(pid_running)
    }

    /// Tests: kills the running helper, as a crash would; the next request
    /// starts another.
    #[cfg(test)]
    pub fn kill_helper(&self) {
        if let Some(pid) = *lock(&self.child) {
            kill_pid(pid);
        }
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
        if let Some(pid) = *lock(&self.child) {
            kill_pid(pid);
        }
        let _ = self.sender.send(Message::Stop);
    }
}

fn kill_pid(pid: u32) {
    platform::kill_pid(pid);
}

fn pid_running(pid: u32) -> bool {
    platform::pid_running(pid)
}

struct Worker {
    paths: EnginePaths,
    scratch: Arc<ScratchSpace>,
    helper: Option<Helper>,
    sequence: u64,
    pid: Arc<Mutex<Option<u32>>>,
    epoch: Arc<AtomicU64>,
    /// `EngineClient::start_background`; the helper (by `epoch`) whose GPU
    /// priority was lowered.
    background: bool,
    lowered: u64,
    #[cfg(test)]
    commands: Arc<Mutex<Vec<Value>>>,
}

impl Worker {
    fn run(mut self, receiver: Receiver<Message>) {
        while let Ok(message) = receiver.recv() {
            match message {
                Message::Request { command, timeout, reply } => {
                    let result = self.exchange(command, timeout);
                    // Once the helper has the GPU open (before, Windows
                    // has no GPU process to set it on).
                    let epoch = self.epoch.load(Ordering::SeqCst);
                    if self.background && result.is_ok() && self.lowered != epoch {
                        self.lowered = epoch;
                        if let Some(helper) = &self.helper {
                            platform::lower_gpu_priority(&helper.child);
                        }
                    }
                    reply(result);
                }
                Message::Stop => break,
            }
        }
        self.close();
        self.scratch.remove();
    }

    fn start(&mut self) -> Result<&mut Helper> {
        if self.helper.as_mut().is_some_and(|helper| matches!(helper.child.try_wait(), Ok(None))) {
            return self.helper.as_mut().ok_or_else(|| anyhow!("The running image engine helper is gone."));
        }
        self.close();
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.scratch.directory.join("engine.log"))
            .context("Could not create the engine log")?;
        let mut cmd = Command::new(&self.paths.helper);
        cmd.arg("--data-dir")
            .arg(&self.paths.data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(log));
        #[cfg(target_os = "linux")]
        cmd.env("SPEKTRAFILM_BACKEND", "wgpu")
            .env("SPEKTRAFILM_REQUIRE_GPU", "1");
        if self.background {
            platform::configure_command_below_normal(&mut cmd);
        } else {
            platform::configure_command_no_window(&mut cmd);
        }
        let mut child = cmd
            .spawn()
            .with_context(|| format!("Could not start the image engine ({})", self.paths.helper.display()))?;
        Job::get().assign(&child);
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            bail!("The image engine started without its pipes.");
        };
        *lock(&self.pid) = Some(child.id());
        self.epoch.fetch_add(1, Ordering::SeqCst);
        let (sender, lines) = mpsc::channel();
        std::thread::Builder::new().name("engine-reader".into()).spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        })?;
        Ok(self.helper.insert(Helper { child, stdin, lines }))
    }

    fn close(&mut self) {
        if let Some(mut helper) = self.helper.take() {
            let _ = helper.child.kill();
            let _ = helper.child.wait();
        }
        *lock(&self.pid) = None;
    }

    fn exchange(&mut self, mut command: Value, timeout: Duration) -> Result<(u64, Value)> {
        self.sequence += 1;
        let request_id = self.sequence;
        command["id"] = json!(request_id);
        #[cfg(test)]
        lock(&self.commands).push(command.clone());
        let mut line = serde_json::to_vec(&command)?;
        line.push(b'\n');
        let helper = self.start()?;
        let sent = crate::trace::enabled().then(Instant::now);
        crate::trace::event("helper_send", || json!({"request": request_id, "command": command["command"]}));
        let reply = (|| -> Result<String> {
            helper.stdin.write_all(&line).map_err(|_| anyhow!(STOPPED))?;
            helper.stdin.flush().map_err(|_| anyhow!(STOPPED))?;
            match helper.lines.recv_timeout(timeout) {
                Ok(line) => Ok(line),
                Err(RecvTimeoutError::Disconnected) => bail!(STOPPED),
                Err(RecvTimeoutError::Timeout) => bail!(
                    "The image engine stopped responding after {} s and was restarted. The graphics driver may have reset; open the image again to retry.",
                    timeout.as_secs()
                ),
            }
        })();
        crate::trace::event("helper_reply", || json!({"request": request_id, "command": command["command"], "ok": reply.is_ok(), "ms": sent.map(elapsed_ms)}));
        let reply = match reply {
            Ok(reply) => reply,
            Err(error) => {
                self.close();
                return Err(error);
            }
        };
        let reply: Value = serde_json::from_str(&reply).context("The image engine sent an invalid response.")?;
        if reply["id"].as_u64() != Some(request_id) {
            self.close();
            bail!("Image engine response is out of sequence.");
        }
        if let Some(error) = reply["error"].as_str().filter(|e| !e.is_empty()) {
            bail!("{error}");
        }
        Ok((request_id, reply["result"].clone()))
    }
}

/// Which engine renders an export. Both use the same parameters, crop and border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportEngine {
    /// `spektrafilm-f64` on the CPU, the reference implementation.
    Reference,
    /// `spektrafilm` (32-bit) on the GPU through wgpu/Vulkan, like the preview.
    Fast,
}

impl ExportEngine {
    pub const ALL: [ExportEngine; 2] = [ExportEngine::Reference, ExportEngine::Fast];

    pub fn title(self) -> &'static str {
        match self {
            Self::Reference => "Reference (CPU, 64-bit)",
            Self::Fast => "Fast (GPU)",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Reference => "reference",
            Self::Fast => "fast",
        }
    }

    /// Fast grain is Fast-only; Reference stays exact.
    pub fn allows_fast_grain(self) -> bool {
        self == Self::Fast
    }

    pub fn from_key(key: &str) -> Self {
        if key == "reference" { Self::Reference } else { Self::Fast }
    }

    /// `SPEKTRAFILM_BACKEND` for the exporter process.
    pub fn backend(self) -> &'static str {
        match self {
            Self::Reference => "cpu",
            Self::Fast => "wgpu",
        }
    }

    pub fn executable(self, paths: &EnginePaths) -> Result<PathBuf> {
        match self {
            Self::Reference => paths.exporter.clone().ok_or_else(|| {
                anyhow!("Reference export needs {EXPORTER_EXE} next to Negs (or SPEKTRAFILM_F64_CLI). Export with Fast (GPU), or install Negs again.")
            }),
            Self::Fast => paths.fast_exporter.clone().ok_or_else(|| {
                anyhow!("Fast (GPU) export needs {FAST_EXPORTER_EXE} next to Negs (or SPEKTRAFILM_F32_CLI). Export with Reference (CPU, 64-bit) instead, or install Negs again.")
            }),
        }
    }

    /// The exporter prints the backend that actually rendered, after the
    /// render. A fast export that didn't fit the GPU reports `CPU (rayon)`.
    pub fn ran_on_gpu_log(log: &str) -> bool {
        log.contains("Backend: wgpu")
    }

    /// Whether the helper's reported backend is the wgpu GPU backend.
    pub fn ran_on_gpu(backend: &str) -> bool {
        backend.starts_with("wgpu")
    }

    /// Fast tiles large frames; Reference stays whole-frame exact.
    pub fn tiles(self, source_pixels: u64) -> bool {
        self == Self::Fast && source_pixels >= TILED_MIN_PIXELS
    }
}

/// Above this many source pixels, a Fast export tiles so a whole-frame
/// render cannot exhaust memory. Below it, whole-frame is faster.
pub const TILED_MIN_PIXELS: u64 = 20_000_000;

/// An export's request, everything the exporter's command line needs.
pub struct ExportRequest {
    pub executable: PathBuf,
    pub engine: ExportEngine,
    pub data: PathBuf,
    pub scratch: PathBuf,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub film: String,
    pub paper: String,
    pub params: Value,
    pub scan_film: bool,
    pub crop: Option<crate::crop::CropSettings>,
    pub border: Option<crate::border::BorderSettings>,
    pub size_arguments: Vec<String>,
    pub save_arguments: Vec<String>,
    /// Render in tiles on this export (large Fast frames).
    pub tiled: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct ExportOutcome {
    /// A fast export ran on the CPU because the GPU couldn't take it.
    pub fell_back_to_cpu: bool,
}

/// A running export. It writes to a hidden sibling of the destination and
/// renames it into place on success; cancel or failure leave an existing
/// destination untouched.
#[derive(Clone, Default)]
pub struct ExportHandle {
    child: Arc<Mutex<Option<u32>>>,
    cancelled: Arc<AtomicBool>,
}

impl ExportHandle {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        if let Some(pid) = *lock(&self.child) {
            kill_pid(pid);
        }
    }

    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Export cancelled")
    }
}
impl std::fmt::Debug for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Cancelled")
    }
}
impl std::error::Error for Cancelled {}

pub fn staging_path(destination: &Path) -> PathBuf {
    let ext = destination.extension().and_then(|e| e.to_str()).unwrap_or("png");
    destination.with_file_name(format!(".negs-{}.{ext}", unique_id()))
}

/// The exporter command: `process`, the request's options, and its log.
fn export_command(request: &ExportRequest, params: &Path, staging: &Path, log: &std::fs::File) -> Result<Command> {
    let mut command = Command::new(&request.executable);
    command
        .arg("process")
        .arg(&request.source)
        .arg("-o")
        .arg(staging)
        .args(["--film", &request.film, "--paper", &request.paper])
        .arg("--params")
        .arg(params)
        .arg("--data-dir")
        .arg(&request.data);
    if request.tiled {
        // Peak memory stays bounded on large frames.
        command.arg("--tiled");
    }
    if request.scan_film {
        command.arg("--scan-film");
    }
    if let Some(crop) = request.crop {
        let r = crop.rect;
        command.args(["--crop".to_string(), format!("{},{},{},{},{}", r.x, r.y, r.width, r.height, crop.angle)]);
    }
    if let Some(border) = request.border {
        command.args(border.arguments());
    }
    command.args(&request.size_arguments);
    command.args(&request.save_arguments);
    command
        .env("SPEKTRAFILM_BACKEND", request.engine.backend())
        .env("SPEKTRAFILM_ROOT", request.data.parent().unwrap_or(request.data.as_path()))
        .env("NEGS_EXPORT_WORKER", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log.try_clone()?));
    #[cfg(target_os = "linux")]
    if request.engine == ExportEngine::Fast {
        // Fast export must use WGPU; never hide GPU failure behind CPU.
        command.arg("--timings").env("SPEKTRAFILM_REQUIRE_GPU", "1");
    }
    Ok(command)
}

/// Waits for the exporter, killing it on cancel or after `limit` seconds.
fn wait_for_export(child: &mut Child, handle: &ExportHandle, started: SystemTime, limit: u64) -> Result<std::process::ExitStatus> {
    let deadline = started + Duration::from_secs(limit);
    loop {
        if handle.cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            *lock(&handle.child) = None;
            return Err(Cancelled.into());
        }
        if let Some(status) = child.try_wait()? {
            *lock(&handle.child) = None;
            return Ok(status);
        }
        if SystemTime::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            *lock(&handle.child) = None;
            bail!("The export stopped responding after {} minutes. If it used Fast (GPU), the graphics driver may have reset.", limit / 60);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Runs the exporter to completion on the calling (worker) thread.
pub fn run_export(request: &ExportRequest, handle: &ExportHandle) -> Result<ExportOutcome> {
    // Destination checks run here, off the window's thread: spun-down
    // external drive must not freeze the window.
    if let Some(folder) = request.destination.parent().filter(|p| !p.as_os_str().is_empty()) {
        if !folder.is_dir() {
            bail!("The folder {} is not available. Choose another folder.", folder.display());
        }
        let probe = staging_path(&request.destination);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
            Ok(_) => {
                let _ = std::fs::remove_file(&probe);
            }
            Err(error) => bail!("Cannot write to {}: {error}", folder.display()),
        }
    }
    let work = request.scratch.join(format!("export-{}", unique_id()));
    std::fs::create_dir_all(&work)?;
    let staging = staging_path(&request.destination);
    let cleanup = || {
        let _ = std::fs::remove_dir_all(&work);
        let _ = std::fs::remove_file(&staging);
    };
    let result = (|| -> Result<ExportOutcome> {
        std::fs::write(work.join(ExportRecord::FILE), serde_json::to_vec(&ExportRecord { staging: staging.clone() })?)?;
        let params = work.join("params.json");
        std::fs::write(&params, serde_json::to_vec(&request.params)?)?;
        let log_path = work.join("export.log");
        let log = std::fs::File::create(&log_path)?;
        let mut command = export_command(request, &params, &staging, &log)?;
        platform::configure_command_no_window(&mut command);
        if handle.cancelled() {
            return Err(Cancelled.into());
        }
        let started = SystemTime::now();
        let mut child = command.spawn().with_context(|| format!("Could not start {}", request.executable.display()))?;
        Job::get().assign(&child);
        *lock(&handle.child) = Some(child.id());
        // A GPU reset can leave the exporter waiting forever; bound it.
        // A tiled CPU export of a large frame can pass 15 minutes.
        let limit = if request.engine == ExportEngine::Fast { 120 } else if request.tiled { 1800 } else { 900 };
        let status = wait_for_export(&mut child, handle, started, limit)?;
        if handle.cancelled() {
            return Err(Cancelled.into());
        }
        let diagnostic = std::fs::read_to_string(&log_path).unwrap_or_default();
        if !status.success() {
            let hint = if request.engine == ExportEngine::Fast && !request.tiled {
                " If the GPU ran out of memory, export with Reference (CPU, 64-bit) instead."
            } else if request.engine == ExportEngine::Fast {
                " If memory ran out, close other apps or export a smaller size."
            } else {
                ""
            };
            let tail: String = if diagnostic.is_empty() {
                "Unknown exporter error".into()
            } else {
                let chars: Vec<char> = diagnostic.chars().collect();
                chars[chars.len().saturating_sub(4000)..].iter().collect()
            };
            bail!("Export failed.{hint}\n{tail}");
        }
        let gpu = ExportEngine::ran_on_gpu_log(&diagnostic);
        if request.engine == ExportEngine::Fast && !gpu {
            bail!("Fast export did not use GPU; destination was not written.\n{diagnostic}");
        }
        // Exit code 0 is not proof: a driver reset during the render can
        // still leave an image of unknown validity.
        if request.engine == ExportEngine::Fast && gpu && crate::host::display_reset_since(started) {
            bail!("The graphics driver reset during the export, so the file may be damaged and was not saved. Export again, or with Reference (CPU, 64-bit).");
        }
        platform::replace_file(&staging, &request.destination)?;
        Ok(ExportOutcome { fell_back_to_cpu: request.engine == ExportEngine::Fast && !gpu })
    })();
    cleanup();
    result
}

/// How long a request may take before the helper counts as hung. Renders of
/// very large photographs on the CPU take minutes.
pub fn timeout_for(command: &str) -> Duration {
    match command {
        "catalog" => Duration::from_secs(60),
        "warm_film" => Duration::from_secs(60),
        _ => Duration::from_secs(20 * 60),
    }
}

pub fn elapsed_ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scratch_folders_of_crashed_launches_are_swept() {
        let root = std::env::temp_dir().join(format!("negs-scratch-{}", unique_id()));
        let live = ScratchSpace::in_root(&root).unwrap();
        // A crashed launch: its lock file exists but nobody holds it.
        let crashed = root.join("crashed");
        std::fs::create_dir_all(crashed.join("export-1")).unwrap();
        let staging = root.join(".negs-abandoned.png");
        std::fs::write(&staging, b"partial").unwrap();
        std::fs::write(crashed.join("export-1").join("export.json"), serde_json::to_vec(&ExportRecord { staging: staging.clone() }).unwrap()).unwrap();
        std::fs::write(root.join("crashed.lock"), b"").unwrap();
        let second = ScratchSpace::in_root(&root).unwrap();
        assert!(!crashed.exists() && !staging.exists(), "the crashed launch's files are gone");
        assert!(live.directory.exists(), "a running launch's folder stays");
        second.remove();
        assert!(!second.directory.exists());
        drop(live);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn export_command_carries_the_requests_options() {
        let log = std::env::temp_dir().join(format!("negs-export-log-{}.txt", unique_id()));
        let log_file = std::fs::File::create(&log).unwrap();
        let request = ExportRequest {
            executable: PathBuf::from("spektrafilm"),
            engine: ExportEngine::Fast,
            data: PathBuf::from("/data"),
            scratch: PathBuf::from("/tmp"),
            source: PathBuf::from("/photos/a.RAW"),
            destination: PathBuf::from("/out/a.png"),
            film: "gold".into(),
            paper: "endura".into(),
            params: json!({}),
            scan_film: true,
            crop: None,
            border: None,
            size_arguments: vec!["--long-edge".into(), "2048".into()],
            save_arguments: vec!["--bit-depth".into(), "8".into()],
            tiled: true,
        };
        let command = export_command(&request, Path::new("/tmp/p.json"), Path::new("/tmp/s.png"), &log_file).unwrap();
        let args: Vec<String> = command.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect();
        assert_eq!(args[0], "process");
        assert_eq!(args[1], "/photos/a.RAW");
        assert_eq!(&args[2..4], ["-o", "/tmp/s.png"]);
        assert!(args.windows(2).any(|pair| pair == ["--film", "gold"]));
        assert!(args.windows(2).any(|pair| pair == ["--paper", "endura"]));
        assert!(args.windows(2).any(|pair| pair == ["--params", "/tmp/p.json"]));
        assert!(args.contains(&"--tiled".to_string()));
        assert!(args.contains(&"--scan-film".to_string()));
        assert!(args.ends_with(&["--bit-depth".into(), "8".into()]));
        let envs: Vec<_> = command
            .get_envs()
            .map(|(key, value)| (key.to_string_lossy().into_owned(), value.map(|v| v.to_string_lossy().into_owned())))
            .collect();
        assert!(envs.contains(&("SPEKTRAFILM_BACKEND".into(), Some(ExportEngine::Fast.backend().into()))));
        #[cfg(target_os = "linux")]
        {
            assert!(envs.contains(&("SPEKTRAFILM_REQUIRE_GPU".into(), Some("1".into()))));
            assert!(!envs.iter().any(|(key, _)| key == "MESA_VK_DEVICE_SELECT"));
        }
        let _ = std::fs::remove_file(&log);
    }

    #[cfg(unix)]
    #[test]
    fn wait_for_export_cancels_and_clears_the_child() {
        let mut child = Command::new("sleep").arg("30").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        let handle = ExportHandle::default();
        *lock(&handle.child) = Some(child.id());
        let cancelling = handle.clone();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            cancelling.cancel();
        });
        let error = wait_for_export(&mut child, &handle, SystemTime::now(), 30).unwrap_err();
        assert!(error.is::<Cancelled>());
        assert!(lock(&handle.child).is_none());
        canceller.join().unwrap();
    }

    #[test]
    fn a_poisoned_lock_still_works() {
        let mutex = Mutex::new(7);
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = mutex.lock().unwrap();
            panic!("poison the lock");
        }));
        assert!(mutex.is_poisoned());
        assert_eq!(*lock(&mutex), 7);
    }

    #[test]
    fn engines_report_the_backend_that_rendered() {
        assert!(ExportEngine::ran_on_gpu_log("…\nBackend: wgpu (Vulkan, NVIDIA)\n"));
        assert!(!ExportEngine::ran_on_gpu_log("Backend: CPU (rayon)"));
        assert!(ExportEngine::ran_on_gpu("wgpu (Vulkan)") && !ExportEngine::ran_on_gpu("CPU (rayon)"));
        assert_eq!(ExportEngine::from_key("reference"), ExportEngine::Reference);
        assert_eq!(ExportEngine::from_key("anything"), ExportEngine::Fast);
    }
}
