use crate::codec::{object, string, text};
use crate::metrics::RECORD;
use crate::spend::{Call, call_from, call_json};
use json::Value;
use sdk::ports::Store;
use sdk::{Block, Message, Role};

const TITLE_LENGTH: usize = 60;
const PLACE: &str = "place";
const ROOT: &str = "root";
const FOLDER: &str = "folder";
const PATH: &str = "path";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub touched: i64,
}

pub struct Log<'a> {
    pub store: &'a dyn Store,
}

pub(crate) fn valid(id: &str) -> bool {
    let allowed = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
    !id.is_empty() && id.chars().all(allowed)
}

fn title(messages: &[Message]) -> String {
    let said = |message: &Message| match message.blocks.first() {
        Some(Block::Text(text)) if message.role == Role::User => Some(text.clone()),
        _ => None,
    };
    let first = messages.iter().find_map(said).unwrap_or_default();
    let line = first.lines().next().unwrap_or_default();
    line.chars().take(TITLE_LENGTH).collect()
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
    pub fn append(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        self.store.append(checked(id)?, messages)
    }

    pub fn rewrite(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        self.store.rewrite(checked(id)?, messages)
    }

    pub fn title(&self, id: &str, title: &str) -> Result<(), String> {
        self.store.name(checked(id)?, title)
    }

    pub fn heading(&self, id: &str, messages: &[Message]) -> String {
        self.named(id).unwrap_or_else(|| title(messages))
    }

    fn named(&self, id: &str) -> Option<String> {
        let text = self.store.title(id)?;
        let line = text.lines().next()?.trim().to_string();
        (!line.is_empty()).then_some(line)
    }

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

    pub fn load(&self, id: &str) -> Result<Vec<Message>, String> {
        self.store.load(checked(id)?)
    }

    pub fn list(&self, root: &str) -> Vec<Summary> {
        let mut ids: Vec<String> = self.store.conversations();
        ids.retain(|id| valid(id) && self.placed(id).as_deref() == Some(root));
        let summary = |id: String| {
            let messages = self.load(&id).ok()?;
            let title = self.heading(&id, &messages);
            let touched = self.touched(&id);
            Some(Summary { id, title, touched })
        };
        let mut listed: Vec<Summary> = ids.into_iter().filter_map(summary).collect();
        listed.sort_unstable_by(|a, b| (b.touched, &b.id).cmp(&(a.touched, &a.id)));
        listed
    }

    fn touched(&self, id: &str) -> i64 {
        let began = id.split('-').next().and_then(|ms| ms.parse().ok());
        let called = self.spending(id).iter().map(|call| call.at).max();
        began.into_iter().chain(called).max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests;
