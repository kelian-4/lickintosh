use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Debug, Default)]
pub struct Progress {
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub cancelled: AtomicBool,
    pub finished: AtomicBool,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 { 0.0 } else { (self.done.load(Ordering::Relaxed) as f64 / total as f64).min(1.0) as f32 }
    }
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub created: Vec<PathBuf>,
    pub errors: Vec<String>,
}

pub fn free_name(dir: &Path, name: &str, suffix: &str) -> PathBuf {
    let direct = dir.join(name);
    if direct.symlink_metadata().is_err() {
        return direct;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (1u32..)
        .map(|n| dir.join(if n == 1 { format!("{stem} {suffix}{ext}") } else { format!("{stem} {suffix} {n}{ext}") }))
        .find(|p| p.symlink_metadata().is_err())
        .unwrap_or(direct)
}

fn size_of(path: &Path) -> u64 {
    let Ok(meta) = path.symlink_metadata() else { return 0 };
    if meta.is_dir() {
        std::fs::read_dir(path).map(|r| r.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0)
    } else {
        meta.len()
    }
}

fn copy_tree(src: &Path, dst: &Path, progress: &Progress) -> std::io::Result<()> {
    if progress.cancelled.load(Ordering::Relaxed) {
        return Err(std::io::Error::other("cancelled"));
    }
    let meta = src.symlink_metadata()?;
    if meta.file_type().is_symlink() {
        std::os::unix::fs::symlink(std::fs::read_link(src)?, dst)?;
        progress.done.fetch_add(meta.len(), Ordering::Relaxed);
    } else if meta.is_dir() {
        std::fs::create_dir(dst)?;
        for item in std::fs::read_dir(src)? {
            let item = item?;
            copy_tree(&item.path(), &dst.join(item.file_name()), progress)?;
        }
        std::fs::set_permissions(dst, meta.permissions())?;
    } else if meta.is_file() {
        let mut input = std::fs::File::open(src)?;
        let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(dst)?;
        let mut buffer = vec![0u8; 1 << 20];
        loop {
            if progress.cancelled.load(Ordering::Relaxed) {
                return Err(std::io::Error::other("cancelled"));
            }
            let n = input.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            output.write_all(&buffer[..n])?;
            progress.done.fetch_add(n as u64, Ordering::Relaxed);
        }
        output.set_permissions(meta.permissions())?;
    } else {
        return Err(std::io::Error::other("unsupported file type"));
    }
    Ok(())
}

fn remove(path: &Path) -> std::io::Result<()> {
    if path.symlink_metadata()?.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) }
}

pub fn run(sources: &[PathBuf], dir: &Path, moving: bool, suffix: &str, progress: &Arc<Progress>) -> Outcome {
    let mut out = Outcome::default();
    progress.total.store(sources.iter().map(|p| size_of(p)).sum(), Ordering::Relaxed);
    for src in sources {
        if progress.cancelled.load(Ordering::Relaxed) {
            break;
        }
        let Some(name) = src.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
        if dir.starts_with(src) {
            out.errors.push(name);
            continue;
        }
        if moving && src.parent() == Some(dir) {
            continue;
        }
        let dst = free_name(dir, &name, suffix);
        if moving {
            let size = size_of(src);
            if std::fs::rename(src, &dst).is_ok() {
                progress.done.fetch_add(size, Ordering::Relaxed);
                out.created.push(dst);
                continue;
            }
        }
        match copy_tree(src, &dst, progress) {
            Ok(()) => {
                if moving && remove(src).is_err() {
                    out.errors.push(name);
                }
                out.created.push(dst);
            }
            Err(_) => {
                let _ = remove(&dst);
                if !progress.cancelled.load(Ordering::Relaxed) {
                    out.errors.push(name);
                }
            }
        }
    }
    progress.finished.store(true, Ordering::Release);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("strata-transfer-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/inner")).unwrap();
        std::fs::create_dir_all(dir.join("dst")).unwrap();
        std::fs::write(dir.join("src/inner/f"), "hello").unwrap();
        dir
    }

    #[test]
    fn copies_trees_without_overwriting() {
        let d = scratch("copy");
        let p = Arc::new(Progress::default());
        let first = run(&[d.join("src")], &d.join("dst"), false, "copie", &p);
        let second = run(&[d.join("src")], &d.join("dst"), false, "copie", &p);
        assert_eq!(first.created, vec![d.join("dst/src")]);
        assert_eq!(second.created, vec![d.join("dst/src copie")]);
        assert_eq!(std::fs::read_to_string(d.join("dst/src copie/inner/f")).unwrap(), "hello");
    }

    #[test]
    fn refuses_to_copy_a_folder_into_itself() {
        let d = scratch("self");
        let out = run(&[d.join("src")], &d.join("src/inner"), false, "copie", &Arc::new(Progress::default()));
        assert!(out.created.is_empty());
        assert_eq!(out.errors, vec!["src"]);
    }

    #[test]
    fn move_removes_the_source() {
        let d = scratch("move");
        run(&[d.join("src")], &d.join("dst"), true, "copie", &Arc::new(Progress::default()));
        assert!(!d.join("src").exists());
        assert!(d.join("dst/src/inner/f").exists());
    }

    #[test]
    fn cancelled_transfer_leaves_nothing() {
        let d = scratch("cancel");
        let p = Arc::new(Progress::default());
        p.cancelled.store(true, Ordering::Relaxed);
        assert!(run(&[d.join("src")], &d.join("dst"), false, "copie", &p).created.is_empty());
    }
}
