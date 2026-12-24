use access::Ledger;
use json::Value;
use remote::{files, journal};
use std::path::{Path, PathBuf};

const KEPT: &str = "entries.json";

pub struct Signed {
    pub home: PathBuf,
}

pub fn seen(home: &Path) -> Vec<(String, u64)> {
    let kept = files::load(home, KEPT);
    let entries = kept.as_array().unwrap_or_default().iter();
    let own = entries.filter(|entry| entry.get("link").is_none());
    let used = own.filter_map(|entry| {
        let id = entry.get("id").and_then(Value::as_str)?;
        let used = entry.get("used").and_then(Value::as_f64)?;
        Some((id.to_string(), used as u64))
    });
    let mut last: Vec<(String, u64)> = Vec::new();
    for (id, at) in used {
        match last.iter_mut().find(|(each, _)| *each == id) {
            Some(found) => found.1 = found.1.max(at),
            None => last.push((id, at)),
        }
    }
    last
}

impl Ledger for Signed {
    fn read(&self) -> Value {
        files::load(&self.home, KEPT)
    }

    fn write(&self, entries: &Value) {
        if let Err(problem) = files::store(&self.home, KEPT, entries) {
            journal::note(&self.home, &problem);
        }
    }
}
