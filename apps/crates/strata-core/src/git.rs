use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn branch(dir: &Path) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(dir).args(["rev-parse", "--abbrev-ref", "HEAD"]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn parse_status(porcelain: &[u8]) -> Vec<(char, PathBuf)> {
    let mut out = Vec::new();
    let mut parts = porcelain.split(|b| *b == 0);
    while let Some(entry) = parts.next() {
        if entry.len() < 4 {
            continue;
        }
        let code = if entry[0] == b'?' { '?' } else if entry[1] != b' ' { entry[1] as char } else { entry[0] as char };
        if entry[0] == b'R' || entry[0] == b'C' {
            parts.next();
        }
        out.push((code, PathBuf::from(String::from_utf8_lossy(&entry[3..]).to_string())));
    }
    out
}

pub fn changes(dir: &Path) -> HashMap<String, char> {
    let mut map = HashMap::new();
    let Ok(prefix) = Command::new("git").arg("-C").arg(dir).args(["rev-parse", "--show-prefix"]).output() else { return map };
    if !prefix.status.success() {
        return map;
    }
    let prefix = PathBuf::from(String::from_utf8_lossy(&prefix.stdout).trim());
    let Ok(status) = Command::new("git").arg("-C").arg(dir).args(["--no-optional-locks", "status", "--porcelain", "-z", "--", "."]).output() else { return map };
    for (code, path) in parse_status(&status.stdout) {
        if let Ok(rest) = path.strip_prefix(&prefix)
            && let Some(first) = rest.components().next()
        {
            map.entry(first.as_os_str().to_string_lossy().to_string()).or_insert(code);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_porcelain_with_renames() {
        let raw = b" M a.rs\0?? new\0R  to\0from\0";
        assert_eq!(parse_status(raw), vec![('M', "a.rs".into()), ('?', "new".into()), ('R', "to".into())]);
    }
}
