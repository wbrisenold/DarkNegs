//! The camera's facts by file (`PhotoFacts`), read on one worker thread the
//! first time they're asked for, for the print's caption and Compare's captions.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use negs_app::photo_facts::PhotoFacts;

type Reader = Arc<dyn Fn(&Path) -> Option<PhotoFacts> + Send + Sync>;
type Notify = Arc<dyn Fn() + Send + Sync>;

struct Shared {
    /// `None` while the worker reads.
    known: Mutex<HashMap<PathBuf, Option<PhotoFacts>>>,
    queue: Mutex<VecDeque<PathBuf>>,
    wake: Condvar,
    /// One worker per cache, started on the first ask.
    started: Mutex<bool>,
    read: Reader,
    notify: Notify,
}

/// Shared state for `Facts`: every clone reads the same cache.
#[derive(Clone)]
pub struct Facts {
    shared: Arc<Shared>,
}

impl Default for Facts {
    fn default() -> Self {
        Self::with_reader(PhotoFacts::read, || {
            negs_app::host::post(|m| {
                m.dirty |= negs_app::model::dirty::CANVAS
                    | negs_app::model::dirty::COMPARE
                    | negs_app::model::dirty::STATUS
            });
        })
    }
}

impl Facts {
    /// A cache with its own reader and redraw notice, so a test can fail a
    /// read without a file.
    pub fn with_reader(
        read: impl Fn(&Path) -> Option<PhotoFacts> + Send + Sync + 'static,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            shared: Arc::new(Shared {
                known: Mutex::new(HashMap::new()),
                queue: Mutex::new(VecDeque::new()),
                wake: Condvar::new(),
                started: Mutex::new(false),
                read: Arc::new(read),
                notify: Arc::new(notify),
            }),
        }
    }

    /// A file's facts once read; the first ask starts reading them, and the
    /// canvas and Compare are redrawn when they're in. A failed read clears
    /// its placeholder, so the next paint asks again.
    pub fn get(&self, path: &Path) -> Option<PhotoFacts> {
        {
            let mut known = self
                .shared
                .known
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(facts) = known.get(path) {
                return facts.clone();
            }
            known.insert(path.to_path_buf(), None);
        }
        self.start();
        let mut queue = self
            .shared
            .queue
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !queue.iter().any(|queued| queued == path) {
            queue.push_back(path.to_path_buf());
            self.shared.wake.notify_one();
        }
        None
    }

    fn start(&self) {
        let mut started = self
            .shared
            .started
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if *started {
            return;
        }
        *started = true;
        let shared = self.shared.clone();
        let spawned = std::thread::Builder::new()
            .name("photo-facts".into())
            .spawn(move || worker(shared));
        if spawned.is_err() {
            // Nothing will drain the queue: let the next ask try again.
            *started = false;
        }
    }
}

fn worker(shared: Arc<Shared>) {
    loop {
        let path = {
            let mut queue = shared
                .queue
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            while queue.is_empty() {
                queue = shared
                    .wake
                    .wait(queue)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
            }
            match queue.pop_front() {
                Some(path) => path,
                None => continue,
            }
        };
        let facts = (shared.read)(&path);
        let found = facts.is_some();
        {
            let mut known = shared
                .known
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            match facts {
                Some(facts) => {
                    known.insert(path, Some(facts));
                }
                None => {
                    known.remove(&path);
                }
            }
        }
        if found {
            (shared.notify)();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    /// Polls, as a paint would, until the worker answers or the test gives up.
    fn wait_for(facts: &Facts, path: &Path) -> Option<PhotoFacts> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if let Some(found) = facts.get(path) {
                return Some(found);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    #[test]
    fn a_failed_read_is_tried_again() {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let facts = Facts::with_reader(
            move |_| {
                if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                    None
                } else {
                    Some(PhotoFacts::default())
                }
            },
            || {},
        );
        let path = Path::new("/nonexistent/negs-photo.jpg");
        assert!(facts.get(path).is_none());
        assert!(wait_for(&facts, path).is_some());
        assert!(calls.load(Ordering::SeqCst) >= 2);
    }

    #[test]
    fn a_poisoned_lock_does_not_panic() {
        let facts = Facts::with_reader(|_| Some(PhotoFacts::default()), || {});
        let shared = facts.shared.clone();
        let _ = std::thread::spawn(move || {
            let _held = shared.known.lock().unwrap();
            panic!("poison the cache lock");
        })
        .join();
        assert!(
            facts
                .get(Path::new("/nonexistent/negs-poisoned.jpg"))
                .is_none()
        );
    }
}
