use super::{INDEX, folder};
use json::Value;
use sdk::ports::Files;

const MARKER: &str = ".consolidated";
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const SESSIONS: f64 = 5.0;

pub struct Due {
    path: String,
    before: Option<String>,
}

impl Due {
    pub fn undo(&self, files: &dyn Files) {
        let _ = match &self.before {
            Some(text) => files.write(&self.path, text),
            None => files.remove(&self.path),
        };
    }
}

fn number(value: Option<&Value>, key: &str) -> f64 {
    let found = value.and_then(|value| value.get(key));
    found.and_then(Value::as_f64).unwrap_or(0.0)
}

pub fn due(files: &dyn Files, root: &str, now_ms: i64) -> Option<Due> {
    let folder = folder(root);
    if !files.exists(&format!("{folder}/{INDEX}")) {
        return None;
    }
    let path = format!("{folder}/{MARKER}");
    let before = match files.exists(&path) {
        true => files.read(&path).ok(),
        false => None,
    };
    let value = before.as_deref().and_then(|text| json::parse(text).ok());
    let at = number(value.as_ref(), "at");
    let sessions = number(value.as_ref(), "sessions") + 1.0;
    let ready = now_ms as f64 - at >= DAY_MS as f64 && sessions >= SESSIONS;
    let (at, sessions) = match ready {
        true => (now_ms as f64, 0.0),
        false => (at, sessions),
    };
    let tally = Value::Object(vec![
        ("at".to_string(), Value::Number(at)),
        ("sessions".to_string(), Value::Number(sessions)),
    ]);
    files.write(&path, &tally.to_json()).ok()?;
    ready.then_some(Due { path, before })
}

#[cfg(test)]
mod tests;
