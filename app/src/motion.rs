//! Whether app should reduce motion.
//! `NEGS_REDUCE_MOTION=1` (or `0`) overrides it, for tests and captures.

use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

/// 0 unknown, 1 motion, 2 reduced; read again every few seconds.
static CACHED: AtomicU8 = AtomicU8::new(0);
static READ_AT: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

pub fn reduced() -> bool {
    if let Some(value) = env_override(std::env::var("NEGS_REDUCE_MOTION").ok().as_deref()) {
        return value;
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
    // Linux app has no portable system API. Keep system preference explicit.
    env_override(std::env::var("NEGS_SYSTEM_REDUCE_MOTION").ok().as_deref()).unwrap_or(false)
}

fn env_override(value: Option<&str>) -> Option<bool> {
    match value?.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::env_override;

    #[test]
    fn parses_motion_override_values() {
        for value in ["1", "true", "YES", " on "] {
            assert_eq!(env_override(Some(value)), Some(true));
        }
        for value in ["0", "false", "NO", " off "] {
            assert_eq!(env_override(Some(value)), Some(false));
        }
        assert_eq!(env_override(Some("maybe")), None);
        assert_eq!(env_override(None), None);
    }

    #[test]
    fn unknown_preference_does_not_enable_reduced_motion() {
        assert!(!super::env_override(Some("unknown")).unwrap_or(false));
    }
}
