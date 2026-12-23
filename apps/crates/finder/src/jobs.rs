use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use strata_core::transfer::{self, Outcome, Progress};

pub fn spawn<T: Send + 'static>(waker: Option<rust_glass::Waker>, work: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
        if let Some(w) = waker {
            w.wake();
        }
    });
    rx
}

pub struct Transfer {
    pub progress: Arc<Progress>,
    pub done: Receiver<Outcome>,
    pub label: String,
    pub target: PathBuf,
}

impl Transfer {
    pub fn start(sources: Vec<PathBuf>, target: PathBuf, moving: bool, suffix: String, waker: Option<rust_glass::Waker>) -> Self {
        let progress = Arc::new(Progress::default());
        let shared = progress.clone();
        let dir = target.clone();
        let label = match sources.as_slice() {
            [one] => one.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            many => format!("{} → {}", many.len(), target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
        };
        let done = spawn(waker, move || transfer::run(&sources, &dir, moving, &suffix, &shared));
        Self { progress, done, label, target }
    }
}

pub struct RepoState {
    pub dir: PathBuf,
    pub branch: Option<String>,
    pub changes: HashMap<String, char>,
}

pub fn repo_state(dir: PathBuf) -> RepoState {
    let branch = strata_core::git::branch(&dir);
    let changes = if branch.is_some() { strata_core::git::changes(&dir) } else { HashMap::new() };
    RepoState { dir, branch, changes }
}
