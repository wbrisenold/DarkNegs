//! The optional RapidRetouch sidecar, shared by the Retouch preview and
//! Quick Export.
//!
//! The engine (AGPL-3.0-only) is installed outside this tree; the app talks
//! to it over its JSON-lines `serve` protocol. The preview uses `open` and
//! `render`; an export opens the full-size developed base and calls `export`,
//! which reruns the same look at full resolution and writes a 16-bit TIFF.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

/// The engine's console script: `NEGS_RETOUCH_ENGINE` (dir or binary), the
/// `setup_retouch.sh` install, then this checkout's `.work` engine.
pub fn engine_binary() -> Option<PathBuf> {
    let mut directories = Vec::new();
    if let Some(value) = std::env::var_os("NEGS_RETOUCH_ENGINE") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
        directories.push(path);
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    if let Some(data) = data {
        directories.push(data.join("negs/retouch/RapidRetouch/engine"));
    }
    // `negs-app` lives in crates/negs-app; the checkout's engine is at the root.
    directories.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.work/RapidRetouch/engine"));
    for directory in directories {
        for relative in [".venv/bin/rapidretouch-engine", ".venv/Scripts/rapidretouch-engine.exe"] {
            let binary = directory.join(relative);
            if binary.is_file() {
                return Some(binary);
            }
        }
    }
    None
}

/// The engine child and its JSON-lines reader.
pub struct RetouchEngine {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    next_id: u64,
}

impl RetouchEngine {
    pub fn start(bin: &Path) -> Result<Self> {
        let mut child = Command::new(bin)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| anyhow!("The retouch engine did not start: {error}"))?;
        let stdin = child.stdin.take().ok_or_else(|| anyhow!("The retouch engine has no input."))?;
        let stdout = child.stdout.take().ok_or_else(|| anyhow!("The retouch engine has no output."))?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                if let Ok(value) = serde_json::from_str::<Value>(&line) {
                    if tx.send(value).is_err() {
                        break;
                    }
                }
            }
        });
        Ok(Self { child, stdin, rx, next_id: 0 })
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next_id += 1;
        let id = self.next_id;
        let line = serde_json::to_string(&json!({"id": id, "method": method, "params": params}))
            .map_err(|error| anyhow!("The retouch request could not be written: {error}"))?;
        writeln!(self.stdin, "{line}")
            .and_then(|_| self.stdin.flush())
            .map_err(|error| anyhow!("The retouch engine stopped: {error}"))?;
        loop {
            let value = self.rx.recv_timeout(Duration::from_secs(600)).map_err(|error| match error {
                mpsc::RecvTimeoutError::Timeout => anyhow!("The retouch engine took too long."),
                mpsc::RecvTimeoutError::Disconnected => anyhow!("The retouch engine stopped."),
            })?;
            // Progress and written events carry no id.
            if value.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(error) = value.get("error") {
                let message = error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("The retouch engine reported an error.");
                return Err(anyhow!("{message}"));
            }
            return Ok(value.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    /// Opens a developed base. The first call loads the models.
    pub fn open(&mut self, path: &Path) -> Result<Value> {
        self.request("open", json!({"path": path.to_string_lossy()}))
    }

    /// Renders the preview in memory (the engine's `render`).
    pub fn render(&mut self, look: Value) -> Result<Value> {
        self.request("render", look)
    }

    /// Fills one painted area with the engine's inpainting model and returns
    /// the new preview. `points` and `radius` are fractions of the long edge,
    /// as the engine's brush takes them.
    pub fn remove(&mut self, points: &[[f64; 2]], radius: f64, look: Value) -> Result<Value> {
        let mut params = look;
        let object = params
            .as_object_mut()
            .ok_or_else(|| anyhow!("The retouch look is not an object."))?;
        object.insert("points".into(), json!(points));
        object.insert("radius".into(), json!(radius));
        if !object.contains_key("kind") {
            object.insert("kind".into(), json!("fill"));
        }
        self.request("remove", params)
    }

    /// Reruns `look` at full resolution and writes a TIFF (16-bit) or JPEG
    /// (8-bit) by the file's extension. Returns the path the engine wrote.
    pub fn export(&mut self, path: &Path, look: Value) -> Result<PathBuf> {
        let mut params = look;
        let object = params
            .as_object_mut()
            .ok_or_else(|| anyhow!("The retouch look is not an object."))?;
        object.insert("path".into(), json!(path.to_string_lossy()));
        let response = self.request("export", params)?;
        let written = response
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("The retouch engine returned no file."))?;
        Ok(PathBuf::from(written))
    }
}

impl Drop for RetouchEngine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
