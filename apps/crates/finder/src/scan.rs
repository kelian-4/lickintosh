use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

pub enum Job {
    Large,
    Duplicates,
    Search(String),
    Tag(String),
}

#[derive(Default)]
pub struct Scanner {
    pending: Option<(Receiver<Vec<PathBuf>>, Arc<AtomicBool>)>,
}

impl Scanner {
    pub fn start(&mut self, job: Job, root: PathBuf, waker: Option<rust_glass::Waker>) {
        self.cancel();
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::spawn(move || {
            let paths = match job {
                Job::Large => strata_core::search::largest(&root, 200, &flag),
                Job::Search(q) => strata_core::search::by_name(&root, &q, 500, &flag),
                Job::Tag(t) => strata_core::tags::tagged(&root, &t, 500, &flag),
                Job::Duplicates => {
                    let found = strata_core::duplicates::candidates(&root, 4096, &flag);
                    strata_core::duplicates::find(&found, |_, _| {}, &flag).into_iter().flat_map(|g| g.paths).collect()
                }
            };
            let _ = tx.send(paths);
            if let Some(w) = waker {
                w.wake();
            }
        });
        self.pending = Some((rx, cancel));
    }

    pub fn cancel(&mut self) {
        if let Some((_, c)) = self.pending.take() {
            c.store(true, Ordering::Relaxed);
        }
    }

    pub fn running(&self) -> bool {
        self.pending.is_some()
    }

    pub fn poll(&mut self) -> Option<Vec<PathBuf>> {
        let paths = self.pending.as_ref()?.0.try_recv().ok()?;
        self.pending = None;
        Some(paths)
    }
}
