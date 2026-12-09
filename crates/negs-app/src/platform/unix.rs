//! Unix (macOS + Linux) implementations of the OS helpers in `crate::platform`.

use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Result, anyhow};

use super::MoveError;

/// Renames `from` over `to`, atomically replacing it.
pub fn replace_file(from: &Path, to: &Path) -> Result<()> {
    std::fs::rename(from, to).map_err(|e| anyhow!("Could not move the file to {}: {}", to.display(), e))
}

/// Moves `from` to `to` without replacing a distinct existing file.
/// Case-only renames of the same file (same dev+ino on case-insensitive APFS)
/// are allowed and performed via `rename`.
pub fn move_no_replace(from: &Path, to: &Path) -> std::result::Result<(), MoveError> {
    if let (Some(a), Some(b)) = (file_identity(from), file_identity(to)) {
        if a == b {
            return std::fs::rename(from, to).map_err(|e| MoveError::Other(e.to_string()));
        }
        return Err(MoveError::Exists);
    }
    match std::fs::hard_link(from, to) {
        Ok(()) => {
            if let Err(e) = std::fs::remove_file(from) {
                let _ = std::fs::remove_file(to);
                return Err(MoveError::Other(e.to_string()));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(MoveError::Exists),
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) || e.raw_os_error() == Some(libc::EOPNOTSUPP) || e.raw_os_error() == Some(libc::EPERM) => {
            if to.exists() {
                return Err(MoveError::Exists);
            }
            std::fs::rename(from, to).map_err(|err| MoveError::Other(err.to_string()))
        }
        Err(e) => Err(MoveError::Other(e.to_string())),
    }
}

pub fn is_in_use_io_error(_error: &std::io::Error) -> bool {
    false
}

/// Device id and inode number: handles case differences and hard links.
pub fn file_identity(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.dev(), meta.ino()))
}

/// Whether two paths name the same file.
pub fn same_file(a: &Path, b: &Path) -> bool {
    if crate::session::same_path(a, b) {
        return true;
    }
    match (file_identity(a), file_identity(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// Marks a file hidden (`UF_HIDDEN` on macOS; dot-prefix convention on Linux).
pub fn hide_file(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        if let Ok(cpath) = CString::new(path.as_os_str().as_bytes()) {
            let flags = std::fs::metadata(path).map(|m| std::os::macos::fs::MetadataExt::st_flags(&m)).unwrap_or(0);
            unsafe {
                let _ = libc::chflags(cpath.as_ptr(), flags | libc::UF_HIDDEN);
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Linux hides a file by giving it a leading dot. Rename in place so
        // `is_hidden` (and every file listing) sees it as hidden.
        let Some(name) = path.file_name() else { return };
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            return;
        }
        let hidden = path.with_file_name(format!(".{name}"));
        let _ = std::fs::rename(path, hidden);
    }
}

pub fn is_hidden(path: &Path, metadata: &std::fs::Metadata) -> bool {
    if path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.')) {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        std::os::macos::fs::MetadataExt::st_flags(metadata) & libc::UF_HIDDEN != 0
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = metadata;
        false
    }
}

pub fn normalize_nfc(text: &str) -> String {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfc().normalize(text).into_owned()
}

/// Case- and diacritic-insensitive substring match (matches Win32
/// `FindNLSStringEx` with `LINGUISTIC_IGNORECASE | LINGUISTIC_IGNOREDIACRITIC`).
pub fn contains_folded(text: &str, word: &str) -> bool {
    fn fold(s: &str) -> String {
        use icu_properties::CodePointMapData;
        use icu_properties::props::GeneralCategory;
        let nfd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd();
        let gc = CodePointMapData::<GeneralCategory>::new();
        nfd.normalize(s)
            .chars()
            .filter(|&c| gc.get(c) != GeneralCategory::NonspacingMark)
            .flat_map(char::to_lowercase)
            .collect()
    }
    fold(text).contains(&fold(word))
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

pub fn settings_dir() -> PathBuf {
    if let Some(dir) = super::profile_override() {
        return dir;
    }
    #[cfg(target_os = "macos")]
    {
        home_dir().join("Library").join("Application Support").join("Negs")
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"))
            .join("negs")
    }
}

pub fn cache_dir() -> PathBuf {
    if let Some(dir) = super::profile_override() {
        return dir.join("Cache");
    }
    #[cfg(target_os = "macos")]
    {
        home_dir().join("Library").join("Caches").join("Negs")
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".cache"))
            .join("negs")
    }
}

pub fn pictures_dir() -> PathBuf {
    #[cfg(not(target_os = "macos"))]
    if let Some(dir) = std::env::var_os("XDG_PICTURES_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    home_dir().join("Pictures")
}

fn clock_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

pub fn monotonic_ticks() -> i64 {
    clock_epoch().elapsed().as_nanos() as i64
}

pub fn ticks_per_second() -> i64 {
    1_000_000_000
}

pub fn ticks_ms(from: i64, to: i64) -> f64 {
    (to - from) as f64 / 1_000_000.0
}

pub struct Job;

impl Job {
    pub fn get() -> &'static Job {
        static JOB: Job = Job;
        &JOB
    }

    pub fn assign(&self, _child: &std::process::Child) {}
}

pub fn configure_command_no_window(_command: &mut Command) {}

pub fn configure_command_below_normal(_command: &mut Command) {}

pub fn lower_gpu_priority(_child: &std::process::Child) {}

pub fn kill_pid(pid: u32) {
    if pid > 0 {
        unsafe {
            let _ = libc::kill(pid as libc::pid_t, libc::SIGKILL);
        }
    }
}

/// Whether `pid` is still alive (not exited and not a zombie waiting to be reaped).
pub fn pid_running(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    // Check if our own child has exited without reaping it (`WNOWAIT`), so
    // `helper_running()` immediately sees a killed helper before the worker reaps it.
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let rc = unsafe {
        libc::waitid(
            libc::P_PID,
            pid as libc::id_t,
            &mut info,
            libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
        )
    };
    if rc == 0 {
        // `si_pid != 0` means the child is already exited/zombied; `0` means still running.
        return unsafe { info.si_pid() == 0 };
    }
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

/// Opens a lock file with a non-blocking exclusive `flock`.
/// Because `flock` is per-open-file-description, even two instances in the same
/// process see each other's lock.
pub fn open_exclusive_lock(path: &Path, create_new: bool) -> std::io::Result<std::fs::File> {
    let file = if create_new {
        std::fs::OpenOptions::new().write(true).create_new(true).open(path)?
    } else {
        std::fs::OpenOptions::new().write(true).open(path)?
    };
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(file)
}

/// Whether the OS logged a display driver reset at or after `since`.
/// Linux keeps no such record: a lost Vulkan device surfaces as a render
/// error instead, so this stays false.
pub fn display_reset_since(_since: SystemTime) -> bool {
    false
}

/// Calls `on_low` once per low-memory spell.
/// Linux polls `MemAvailable` in `/proc/meminfo` every 5 s, under 10% of
/// `MemTotal` counts as low, and it re-arms above 15%.
pub fn watch_memory_pressure(on_low: impl Fn() + Send + 'static) {
    #[cfg(not(target_os = "macos"))]
    std::thread::Builder::new().name("memory-pressure".into()).spawn(move || {
        let mut low = false;
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let Some((available, total)) = mem_available() else { return };
            if total == 0 {
                continue;
            }
            let ratio = available as f64 / total as f64;
            if !low && ratio < 0.10 {
                low = true;
                on_low();
            } else if low && ratio > 0.15 {
                low = false;
            }
        }
    }).ok();
    // No macOS poll yet: the shared app has no low-memory source there.
    #[cfg(target_os = "macos")]
    {
        let _ = on_low;
    }
}

/// `MemAvailable` and `MemTotal` in bytes from `/proc/meminfo`.
#[cfg(not(target_os = "macos"))]
fn mem_available() -> Option<(u64, u64)> {
    parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// `MemAvailable` and `MemTotal` in bytes; `MemAvailable` is absent before
/// kernel 3.14, and both are listed in kB.
fn parse_meminfo(text: &str) -> Option<(u64, u64)> {
    let field = |name: &str| -> Option<u64> {
        text.lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|kb| kb.parse::<u64>().ok())
            .map(|kb| kb.saturating_mul(1024))
    };
    Some((field("MemAvailable:")?, field("MemTotal:")?))
}

/// Active display's ICC profile bytes and label: CoreGraphics on macOS, the X11
/// root window's `_ICC_PROFILE` elsewhere. Wayland has no equivalent core
/// property, so an untagged display stays plain sRGB.
pub fn monitor_icc_profile_bytes() -> Option<(Vec<u8>, PathBuf)> {
    #[cfg(target_os = "macos")]
    {
        monitor_icc_macos(None)
    }
    #[cfg(not(target_os = "macos"))]
    {
        x11_icc_profile()
    }
}

/// Monitor ICC bytes for a platform display id: macOS `CGDirectDisplayID`, else
/// the X11 root window, which is per screen rather than per output.
pub fn monitor_icc_profile_bytes_for_display(display_id: u32) -> Option<(Vec<u8>, PathBuf)> {
    #[cfg(target_os = "macos")]
    {
        monitor_icc_macos(Some(display_id)).or_else(|| monitor_icc_macos(None))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = display_id;
        x11_icc_profile()
    }
}

/// X11 root window `_ICC_PROFILE` (ICM blob).
/// Loaded through `libX11` at run time, so a Wayland install needs no X11 build
/// dependency and an absent X server just means plain sRGB.
#[cfg(not(target_os = "macos"))]
fn x11_icc_profile() -> Option<(Vec<u8>, PathBuf)> {
    use std::ffi::{CStr, c_char, c_int, c_long, c_ulong, c_void};
    use std::ptr;

    /// Opaque `Display`.
    type XDisplay = c_void;
    /// `XID`, `Window` and `Atom` are all `unsigned long`.
    type XId = c_ulong;
    type XOpenDisplay = unsafe extern "C" fn(*const c_char) -> *mut XDisplay;
    type XCloseDisplay = unsafe extern "C" fn(*mut XDisplay) -> c_int;
    type XDefaultRootWindow = unsafe extern "C" fn(*mut XDisplay) -> XId;
    type XInternAtom = unsafe extern "C" fn(*mut XDisplay, *const c_char, c_int) -> XId;
    type XGetWindowProperty = unsafe extern "C" fn(
        *mut XDisplay,
        XId,
        XId,
        c_long,
        c_long,
        c_int,
        XId,
        *mut XId,
        *mut c_int,
        *mut c_ulong,
        *mut c_ulong,
        *mut *mut u8,
    ) -> c_int;
    type XFree = unsafe extern "C" fn(*mut c_void) -> c_int;

    /// Bytes wanted, in Xlib's 32-bit units: 2 MB covers any display profile.
    const LENGTH: c_long = 512 * 1024;
    /// `Success`.
    const SUCCESS: c_int = 0;
    /// `XA_CARDINAL`, a predefined atom.
    const CARDINAL: XId = 6;

    // SAFETY: libX11's documented C signatures. The handle is never closed, so
    // every symbol stays mapped for the process lifetime.
    let lib = unsafe { libc::dlopen(c"libX11.so.6".as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
    if lib.is_null() {
        return None;
    }
    unsafe {
        let symbol = |name: &CStr| -> Option<*mut c_void> {
            let address = libc::dlsym(lib, name.as_ptr());
            (!address.is_null()).then_some(address)
        };
        let open_display: XOpenDisplay = std::mem::transmute(symbol(c"XOpenDisplay")?);
        let close_display: XCloseDisplay = std::mem::transmute(symbol(c"XCloseDisplay")?);
        let root_window: XDefaultRootWindow = std::mem::transmute(symbol(c"XDefaultRootWindow")?);
        let intern_atom: XInternAtom = std::mem::transmute(symbol(c"XInternAtom")?);
        let get_property: XGetWindowProperty = std::mem::transmute(symbol(c"XGetWindowProperty")?);
        let free: XFree = std::mem::transmute(symbol(c"XFree")?);

        let display = open_display(ptr::null());
        if display.is_null() {
            return None;
        }
        let profile = {
            let root = root_window(display);
            // `True`: don't create the atom. `0` means no colour daemon set a
            // profile, and Xlib fatal-errors on `XGetWindowProperty` for atom 0.
            let atom = intern_atom(display, c"_ICC_PROFILE".as_ptr(), 1);
            let mut kind: XId = 0;
            let mut format = 0;
            let mut count = 0;
            let mut after = 0;
            let mut data: *mut u8 = ptr::null_mut();
            let status = if atom == 0 {
                -1
            } else {
                get_property(display, root, atom, 0, LENGTH, 0, CARDINAL, &mut kind, &mut format, &mut count, &mut after, &mut data)
            };
            let read = (status == SUCCESS && format == 8 && !data.is_null())
                .then(|| std::slice::from_raw_parts(data, count as usize).to_vec());
            if !data.is_null() {
                free(data.cast());
            }
            read
        };
        close_display(display);

        let profile = profile?;
        // `acsp` at byte 36 is the ICC header signature.
        if profile.len() < 40 || &profile[36..40] != b"acsp" {
            return None;
        }
        let label = crate::icc::profile_name(&profile).unwrap_or_else(|| "display.icc".to_string());
        Some((profile, PathBuf::from(label)))
    }
}

/// macOS CoreGraphics ICC lookup for a specific display ID (or the main display if `None`).
#[cfg(target_os = "macos")]
pub fn monitor_icc_macos(display_id: Option<u32>) -> Option<(Vec<u8>, PathBuf)> {
    use std::ffi::c_void;

    #[link(name = "CoreGraphics", kind = "framework")]
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayCopyColorSpace(display: u32) -> *mut c_void;
        fn CGColorSpaceCopyICCData(space: *const c_void) -> *const c_void;
        fn CFDataGetLength(the_data: *const c_void) -> isize;
        fn CFDataGetBytePtr(the_data: *const c_void) -> *const u8;
        fn CFRelease(cf: *const c_void);
    }

    unsafe {
        let id = display_id.unwrap_or_else(|| CGMainDisplayID());
        let space = CGDisplayCopyColorSpace(id);
        if space.is_null() {
            return None;
        }
        let data = CGColorSpaceCopyICCData(space);
        CFRelease(space);
        if data.is_null() {
            return None;
        }
        let len = CFDataGetLength(data);
        let ptr = CFDataGetBytePtr(data);
        let bytes = if len > 0 && !ptr.is_null() {
            Some(std::slice::from_raw_parts(ptr, len as usize).to_vec())
        } else {
            None
        };
        CFRelease(data);
        bytes.map(|b| {
            let label = crate::icc::profile_name(&b).unwrap_or_else(|| format!("display-{id}.icc"));
            (b, PathBuf::from(label))
        })
    }
}

// MARK: FolderWatch

struct WatchStop {
    stopped: Mutex<bool>,
    condvar: Condvar,
}

/// One folder read, sides kept apart: photographs and other files in `tree`,
/// `.negs` sidecars in `sidecars`. A save then reads as a sidecar write.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Snapshot {
    tree: Vec<Entry>,
    sidecars: Vec<Entry>,
}

/// Name, size, modification time.
type Entry = (String, u64, Option<SystemTime>);

/// Time between folder reads without kernel events, and time a change must
/// hold still before it's reported. A burst (Import Photos, a copy in
/// progress) lands as one call.
const POLL: Duration = Duration::from_millis(500);

/// Idle wait for a kernel event.
const IDLE: Duration = Duration::from_millis(500);

/// What a settled change touched: the tree, or these `.negs` names.
#[derive(Debug, PartialEq, Eq)]
enum Change {
    Tree,
    Sidecars(Vec<String>),
}

/// Lightweight folder watcher for POSIX platforms: notifies immediately on
/// start, then once a change settles. A settled change that moved only `.negs`
/// sidecars calls `sidecars`, so a save never lists the folder again.
pub struct FolderWatch(Arc<WatchStop>);

impl FolderWatch {
    pub fn start(
        folder: &Path,
        mut changed: impl FnMut() + Send + 'static,
        mut sidecars: impl FnMut(&[String]) + Send + 'static,
    ) -> std::io::Result<Self> {
        let stop = Arc::new(WatchStop { stopped: Mutex::new(false), condvar: Condvar::new() });
        let worker_stop = stop.clone();
        let folder = folder.to_path_buf();
        std::thread::Builder::new().name("filmstrip-folder".into()).spawn(move || {
            // `None`: the filesystem reports no events, so the timer answers.
            let events = Events::open(&folder);
            let mut last = snapshot(&folder);
            changed();
            loop {
                if stopped(&worker_stop) {
                    return;
                }
                // Idle: one wait, no folder read. Kernel events or the timer.
                let news = match &events {
                    Some(events) => events.wait(IDLE),
                    None => sleep_until(POLL, &worker_stop),
                };
                if !news || stopped(&worker_stop) {
                    continue;
                }
                // A copy still writing keeps changing: hold until one read
                // matches the one before it.
                let Some(settled) = settle(&folder, &last, || match &events {
                    Some(events) => {
                        events.wait(POLL);
                        !stopped(&worker_stop)
                    }
                    None => sleep_until(POLL, &worker_stop),
                }) else {
                    if stopped(&worker_stop) {
                        return;
                    }
                    continue;
                };
                let change = diff(&last, &settled);
                last = settled;
                match change {
                    None => {}
                    Some(Change::Tree) => changed(),
                    Some(Change::Sidecars(names)) => sidecars(&names),
                }
            }
        })?;
        Ok(Self(stop))
    }
}

fn snapshot(folder: &Path) -> Snapshot {
    let Ok(entries) = std::fs::read_dir(folder) else { return Snapshot::default() };
    let mut snapshot = Snapshot::default();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // A sidecar's hidden staging file: gone before its rename lands.
        if is_staging(&name) {
            continue;
        }
        let Some(meta) = entry.metadata().ok() else { continue };
        let entry = (name.clone(), meta.len(), meta.modified().ok());
        if is_sidecar(&name) {
            snapshot.sidecars.push(entry);
        } else {
            snapshot.tree.push(entry);
        }
    }
    snapshot.tree.sort_by(|a, b| a.0.cmp(&b.0));
    snapshot.sidecars.sort_by(|a, b| a.0.cmp(&b.0));
    snapshot
}

/// A `.negs` file beside a photograph (`sidecar::sidecar_path`).
fn is_sidecar(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, extension)| extension.eq_ignore_ascii_case(negs_library::sidecar::EXTENSION))
}

/// A hidden `.<name>.<pid>-<n>.tmp` a sidecar write goes through.
fn is_staging(name: &str) -> bool {
    name.starts_with('.') && name.ends_with(".tmp")
}

/// Reads until one read matches the one before it: a copy in progress keeps
/// changing. `None` when nothing moved, or the watch ended first.
fn settle(folder: &Path, last: &Snapshot, mut wait: impl FnMut() -> bool) -> Option<Snapshot> {
    let mut settled = snapshot(folder);
    while settled != *last {
        if !wait() {
            return None;
        }
        let next = snapshot(folder);
        if next == settled {
            return Some(settled);
        }
        settled = next;
    }
    None
}

/// What moved between two reads: the tree first, then sidecar names.
fn diff(last: &Snapshot, settled: &Snapshot) -> Option<Change> {
    if settled.tree != last.tree {
        return Some(Change::Tree);
    }
    let names = moved_sidecars(&last.sidecars, &settled.sidecars);
    (!names.is_empty()).then_some(Change::Sidecars(names))
}

/// Every `.negs` name added, removed or rewritten between two reads. Both
/// lists are sorted by name.
fn moved_sidecars(last: &[Entry], settled: &[Entry]) -> Vec<String> {
    let mut names = Vec::new();
    for entry in settled {
        if entry_of(last, &entry.0) != Some(entry) {
            names.push(entry.0.clone());
        }
    }
    for entry in last {
        if entry_of(settled, &entry.0).is_none() {
            names.push(entry.0.clone());
        }
    }
    names
}

fn entry_of<'a>(list: &'a [Entry], name: &str) -> Option<&'a Entry> {
    list.binary_search_by(|entry| entry.0.as_str().cmp(name)).ok().map(|index| &list[index])
}

fn stopped(stop: &WatchStop) -> bool {
    *stop.stopped.lock().unwrap_or_else(|e| e.into_inner())
}

/// Waits `wait`, or less when Drop asks. `false`: the watch is over.
fn sleep_until(wait: Duration, stop: &WatchStop) -> bool {
    let guard = stop.stopped.lock().unwrap_or_else(|e| e.into_inner());
    let (guard, _) = stop.condvar.wait_timeout(guard, wait).unwrap_or_else(|e| e.into_inner());
    !*guard
}

/// The kernel's news that `folder` moved, on Linux. `None` when it can't be
/// had (network share, watch limit): the timer then reads the folder.
#[cfg(target_os = "linux")]
struct Events {
    fd: libc::c_int,
}

#[cfg(target_os = "linux")]
impl Events {
    fn open(folder: &Path) -> Option<Events> {
        use std::os::unix::ffi::OsStrExt;
        let mut path = folder.as_os_str().as_bytes().to_vec();
        path.push(0);
        let mask = libc::IN_CREATE
            | libc::IN_DELETE
            | libc::IN_MOVED_FROM
            | libc::IN_MOVED_TO
            | libc::IN_CLOSE_WRITE
            | libc::IN_ATTRIB
            | libc::IN_ONLYDIR;
        unsafe {
            let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
            if fd < 0 {
                return None;
            }
            if libc::inotify_add_watch(fd, path.as_ptr().cast(), mask) < 0 {
                libc::close(fd);
                return None;
            }
            Some(Events { fd })
        }
    }

    /// Waits for the folder to report something, or for `wait` to pass.
    /// `false`: nothing happened within `wait`.
    fn wait(&self, wait: Duration) -> bool {
        let mut event = libc::pollfd { fd: self.fd, events: libc::POLLIN, revents: 0 };
        let millis = wait.as_millis().min(i32::MAX as u128) as libc::c_int;
        if unsafe { libc::poll(&mut event, 1, millis) } <= 0 {
            return false;
        }
        // Drain, so the next wait starts on the next change.
        let mut buffer = [0u8; 4096];
        loop {
            let read = unsafe { libc::read(self.fd, buffer.as_mut_ptr().cast(), buffer.len()) };
            if read < buffer.len() as isize {
                break;
            }
        }
        true
    }
}

#[cfg(target_os = "linux")]
impl Drop for Events {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.fd);
        }
    }
}

/// Linux has the events; elsewhere the timer reads the folder.
#[cfg(not(target_os = "linux"))]
struct Events;

#[cfg(not(target_os = "linux"))]
impl Events {
    fn open(_folder: &Path) -> Option<Events> {
        None
    }

    fn wait(&self, _wait: Duration) -> bool {
        false
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        let mut stopped = self.0.stopped.lock().unwrap();
        *stopped = true;
        self.0.condvar.notify_all();
    }
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;

    /// A sidecar write moves no photograph, so the tree stays still.
    #[test]
    fn a_sidecar_write_leaves_the_tree_alone() {
        let folder = std::env::temp_dir().join(format!("negs-folder-watch-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.raf"), b"raw").unwrap();
        let first = snapshot(&folder);
        std::fs::write(folder.join("a.raf.negs"), b"{\"v\":1}").unwrap();
        std::fs::write(folder.join(".a.raf.negs.7-0.tmp"), b"x").unwrap();
        let second = snapshot(&folder);
        assert_eq!(first.tree, second.tree, "sidecar wrote, tree did not");
        assert_ne!(first.sidecars, second.sidecars);
        std::fs::write(folder.join("b.raf"), b"raw").unwrap();
        assert_ne!(second.tree, snapshot(&folder).tree, "new photograph moves the tree");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn sidecar_and_staging_names_read_apart() {
        assert!(is_sidecar("IMG_0001.RAF.negs"));
        assert!(is_sidecar("IMG_0001.negS"));
        assert!(!is_sidecar("IMG_0001.RAF"));
        assert!(is_staging(".IMG_0001.RAF.negs.4242-0.tmp"));
        assert!(!is_staging("IMG_0001.RAF.negs"));
    }

    /// A sidecar-only change names the sidecars that moved; a photograph wins.
    #[test]
    fn a_sidecar_event_names_what_moved() {
        let last = Snapshot {
            tree: vec![("a.raf".into(), 3, None)],
            sidecars: vec![("a.raf.negs".into(), 10, None)],
        };
        let settled = Snapshot {
            tree: vec![("a.raf".into(), 3, None)],
            sidecars: vec![("a.raf.negs".into(), 11, None), ("b.raf.negs".into(), 5, None)],
        };
        assert_eq!(diff(&last, &settled), Some(Change::Sidecars(vec!["a.raf.negs".into(), "b.raf.negs".into()])));
        // Back the other way: a rewrite and a removal both count.
        assert_eq!(diff(&settled, &last), Some(Change::Sidecars(vec!["a.raf.negs".into(), "b.raf.negs".into()])));
        // A photograph moves with the sidecars: the caller lists then.
        let with_photo = Snapshot { tree: vec![("a.raf".into(), 3, None), ("c.raf".into(), 4, None)], ..settled.clone() };
        assert_eq!(diff(&last, &with_photo), Some(Change::Tree));
    }

    /// A burst holds until two reads agree, then reports once.
    #[test]
    fn settling_holds_a_burst_until_two_reads_agree() {
        let folder = std::env::temp_dir().join(format!("negs-folder-settle-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.raf"), b"one").unwrap();
        let last = snapshot(&folder);
        std::fs::write(folder.join("b.raf"), b"two").unwrap();
        let mut waits = 0;
        let settled = settle(&folder, &last, || {
            waits += 1;
            if waits <= 2 {
                std::fs::write(folder.join(format!("copy-{waits}.raf")), b"part").unwrap();
            }
            true
        })
        .expect("a settled change");
        assert_eq!(waits, 3, "held through the burst, reported once stable");
        assert_eq!(settled.tree.len(), 4, "a.raf, b.raf, copy-1.raf, copy-2.raf");
        // A watch that ends mid-burst reports nothing.
        std::fs::write(folder.join("late.raf"), b"later").unwrap();
        assert!(settle(&folder, &last, || false).is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// `/proc/meminfo` in bytes; no answer without `MemAvailable`.
    #[test]
    fn meminfo_reads_available_against_total() {
        let text = "MemTotal:       16000000 kB\nMemFree:  1000 kB\nMemAvailable:    4000000 kB\n";
        assert_eq!(parse_meminfo(text), Some((4_000_000 * 1024, 16_000_000 * 1024)));
        assert_eq!(parse_meminfo("MemTotal: 1 kB\n"), None);
    }
}
