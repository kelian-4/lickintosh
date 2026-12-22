use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

fn walk(root: &Path, cancelled: &AtomicBool, mut visit: impl FnMut(&std::fs::DirEntry, &std::fs::Metadata)) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancelled.load(Ordering::Relaxed) {
            return;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            visit(&entry, &meta);
            if meta.is_dir() {
                stack.push(entry.path());
            }
        }
    }
}

pub fn largest(root: &Path, count: usize, cancelled: &AtomicBool) -> Vec<PathBuf> {
    let mut files: Vec<(u64, PathBuf)> = Vec::new();
    walk(root, cancelled, |entry, meta| {
        if meta.is_file() {
            files.push((meta.len(), entry.path()));
            if files.len() >= count.saturating_mul(8) {
                files.sort_by(|a, b| b.0.cmp(&a.0));
                files.truncate(count);
            }
        }
    });
    files.sort_by(|a, b| b.0.cmp(&a.0));
    files.truncate(count);
    files.into_iter().map(|(_, p)| p).collect()
}

fn rank(name: &str, query: &str) -> Option<u8> {
    if name == query {
        Some(0)
    } else if name.starts_with(query) {
        Some(1)
    } else if name.contains(query) {
        Some(2)
    } else {
        None
    }
}

pub fn by_name(root: &Path, query: &str, limit: usize, cancelled: &AtomicBool) -> Vec<PathBuf> {
    let query = query.to_lowercase();
    let mut found: Vec<(u8, usize, PathBuf)> = Vec::new();
    walk(root, cancelled, |entry, _| {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if let Some(r) = rank(&name, &query) {
            let path = entry.path();
            found.push((r, path.components().count(), path));
        }
    });
    found.sort();
    found.truncate(limit);
    found.into_iter().map(|(_, _, p)| p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("strata-search-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        dir
    }

    #[test]
    fn largest_returns_biggest_first() {
        let d = scratch("large");
        std::fs::write(d.join("small"), "x").unwrap();
        std::fs::write(d.join("sub/big"), "xxxxxxxx").unwrap();
        std::fs::write(d.join("mid"), "xxxx").unwrap();
        assert_eq!(largest(&d, 2, &AtomicBool::new(false)), vec![d.join("sub/big"), d.join("mid")]);
    }

    #[test]
    fn exact_name_ranks_before_partial() {
        let d = scratch("name");
        std::fs::write(d.join("note-old"), "").unwrap();
        std::fs::write(d.join("sub/note"), "").unwrap();
        assert_eq!(by_name(&d, "Note", 10, &AtomicBool::new(false))[0], d.join("sub/note"));
    }
}
