use serde_json::{Map, Value};
use std::path::PathBuf;

fn file(app: &str) -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("lickintosh").join(format!("{app}.json"))
}

pub fn load(app: &str) -> Map<String, Value> {
    std::fs::read_to_string(file(app)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

pub fn save(app: &str, values: &Map<String, Value>) -> std::io::Result<()> {
    let path = file(app);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, Value::Object(values.clone()).to_string())
}
