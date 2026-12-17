//! Whether app should reduce motion.
//! `NEGS_REDUCE_MOTION=1` (or `0`) overrides it, for tests and captures.

use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

/// 0 unknown, 1 motion, 2 reduced; read again every few seconds.
static CACHED: AtomicU8 = AtomicU8::new(0);
static READ_AT: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

pub fn reduced() -> bool {
    if let Ok(v) = std::env::var("NEGS_REDUCE_MOTION") {
        return v == "1";
    }
    let mut at = READ_AT.lock().expect("lock poisoned");
    if at.is_none_or(|t| t.elapsed() > Duration::from_secs(3))
        || CACHED.load(Ordering::Relaxed) == 0
    {
        CACHED.store(if system_reduced() { 2 } else { 1 }, Ordering::Relaxed);
        *at = Some(Instant::now());
    }
    CACHED.load(Ordering::Relaxed) == 2
}

fn system_reduced() -> bool {
    false
}
