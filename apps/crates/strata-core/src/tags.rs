use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const ATTRIBUTE: &str = "user.xdg.tags";

pub const COLORS: [(&str, u32); 7] = [
    ("Rouge", 0xFF453A),
    ("Orange", 0xFF9F0A),
    ("Jaune", 0xFFD60A),
    ("Vert", 0x32D74B),
    ("Bleu", 0x0A84FF),
    ("Violet", 0xBF5AF2),
    ("Gris", 0x8E8E93),
];

pub fn read(path: &Path) -> Vec<String> {
    let Ok(Some(raw)) = xattr::get(path, ATTRIBUTE) else { return Vec::new() };
    String::from_utf8_lossy(&raw).split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect()
}

pub fn toggle(path: &Path, tag: &str) -> std::io::Result<()> {
    let mut tags = read(path);
    match tags.iter().position(|t| t == tag) {
        Some(i) => {
            tags.remove(i);
        }
        None => tags.push(tag.to_string()),
    }
    if tags.is_empty() { xattr::remove(path, ATTRIBUTE) } else { xattr::set(path, ATTRIBUTE, tags.join(",").as_bytes()) }
}

pub fn tagged(root: &Path, tag: &str, limit: usize, cancelled: &AtomicBool) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancelled.load(Ordering::Relaxed) || found.len() >= limit {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            if read(&path).iter().any(|t| t == tag) {
                found.push(path.clone());
            }
            if kind.is_dir() {
                stack.push(path);
            }
        }
    }
    found.sort();
    found.truncate(limit);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_adds_then_removes_and_search_finds_it() {
        let dir = std::env::temp_dir().join(format!("strata-tags-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("f");
        std::fs::write(&file, "x").unwrap();
        toggle(&file, "Rouge").unwrap();
        assert_eq!(read(&file), vec!["Rouge"]);
        assert_eq!(tagged(&dir, "Rouge", 10, &AtomicBool::new(false)), vec![file.clone()]);
        toggle(&file, "Rouge").unwrap();
        assert!(read(&file).is_empty());
    }
}
