use crate::codec::{object, string, text};
use crate::metrics::RECORD;
use crate::spend::{Call, call_from, call_json};
use json::Value;
use sdk::ports::Store;

const PLACE: &str = "place";
const ROOT: &str = "root";
const FOLDER: &str = "folder";
const PATH: &str = "path";

pub struct Log<'a> {
    pub store: &'a dyn Store,
}

pub(crate) fn valid(id: &str) -> bool {
    let allowed = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
    !id.is_empty() && id.chars().all(allowed)
}

fn checked(id: &str) -> Result<&str, String> {
    if valid(id) {
        Ok(id)
    } else {
        Err(format!(
            "`{id}` is not a session id; pick one from the list"
        ))
    }
}

impl Log<'_> {
    pub fn spent(&self, id: &str, call: &Call) -> Result<(), String> {
        self.store.spend(checked(id)?, &call_json(call))
    }

    pub fn spending(&self, id: &str) -> Vec<Call> {
        let Ok(id) = checked(id) else {
            return Vec::new();
        };
        let lines = self.store.spending(id);
        let calls = lines.iter().filter(|line| line.get(RECORD).is_none());
        calls.map(call_from).collect()
    }

    pub fn note(&self, id: &str, record: &Value) -> Result<(), String> {
        self.store.spend(checked(id)?, record)
    }

    pub fn records(&self, id: &str) -> Vec<Value> {
        let Ok(id) = checked(id) else {
            return Vec::new();
        };
        let mut lines = self.store.spending(id);
        lines.retain(|line| line.get(RECORD).is_some());
        lines
    }

    pub fn place(&self, id: &str, root: &str) -> Result<(), String> {
        if self.placed(id).as_deref() == Some(root) {
            return Ok(());
        }
        self.note(
            id,
            &object(vec![(RECORD, string(PLACE)), (ROOT, string(root))]),
        )
    }

    pub fn placed(&self, id: &str) -> Option<String> {
        let records = self.records(id);
        let place = records
            .iter()
            .rev()
            .find(|record| text(record, RECORD) == PLACE)?;
        Some(text(place, ROOT).to_string())
    }

    pub fn widened(&self, id: &str, folder: &str) -> Result<(), String> {
        if self.folders(id).iter().any(|kept| kept == folder) {
            return Ok(());
        }
        self.note(
            id,
            &object(vec![(RECORD, string(FOLDER)), (PATH, string(folder))]),
        )
    }

    pub fn folders(&self, id: &str) -> Vec<String> {
        let records = self.records(id);
        let added = records
            .iter()
            .filter(|record| text(record, RECORD) == FOLDER);
        added.map(|record| text(record, PATH).to_string()).collect()
    }
}

#[cfg(test)]
mod tests;
