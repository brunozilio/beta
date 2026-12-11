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
mod tests {
    use super::{DAY_MS, due};
    use sdk::ports::Files;
    use testkit::Memory;

    fn memory() -> String {
        format!("/work/{}/memory", sys::brand::folder())
    }

    #[test]
    fn nothing_is_counted_or_consolidated_without_an_index() {
        let disk = Memory::default();
        assert!(due(&disk, "/work", DAY_MS * 10).is_none());
        assert!(!disk.exists(&format!("{}/.consolidated", memory())));
    }

    #[test]
    fn the_fifth_session_a_day_after_the_last_pass_is_due_and_starts_the_count_again() {
        let disk = Memory::default();
        disk.write(&format!("{}/MEMORY.md", memory()), "- [A](a.md) — a")
            .unwrap();
        let now = DAY_MS * 10;
        for _ in 0..4 {
            assert!(due(&disk, "/work", now).is_none());
        }
        assert!(due(&disk, "/work", now).is_some());
        for _ in 0..5 {
            assert!(due(&disk, "/work", now + DAY_MS - 1).is_none());
        }
        assert!(due(&disk, "/work", now + DAY_MS).is_some());
    }

    #[test]
    fn a_pass_that_could_not_start_leaves_the_count_as_it_was() {
        let disk = Memory::default();
        disk.write(&format!("{}/MEMORY.md", memory()), "- [A](a.md) — a")
            .unwrap();
        let marker = format!("{}/.consolidated", memory());
        for _ in 0..4 {
            due(&disk, "/work", DAY_MS);
        }
        let before = disk.read(&marker).unwrap();
        due(&disk, "/work", DAY_MS).unwrap().undo(&disk);
        assert_eq!(disk.read(&marker).unwrap(), before);
        assert!(due(&disk, "/work", DAY_MS).is_some());
    }
}
