use super::{JsonFiles, safe};
use json::Value;
use sdk::ports::Store;
use sdk::{Block, Message, Role};

const TITLE_CHARS: usize = 60;
const RECORD: &str = "record";
const PLACE: &str = "place";
const ROOT: &str = "root";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub touched: i64,
}

fn first_line(messages: &[Message]) -> String {
    let said = |message: &Message| match message.blocks.first() {
        Some(Block::Text(text)) if message.role == Role::User => Some(text.clone()),
        _ => None,
    };
    let first = messages.iter().find_map(said).unwrap_or_default();
    let line = first.lines().next().unwrap_or_default();
    line.chars().take(TITLE_CHARS).collect()
}

fn text<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

impl JsonFiles<'_> {
    pub fn heading(&self, id: &str, messages: &[Message]) -> String {
        self.named(id).unwrap_or_else(|| first_line(messages))
    }

    pub fn set_title(&self, id: &str, title: &str) -> Result<String, String> {
        let chosen: String = title.trim().chars().take(TITLE_CHARS).collect();
        if chosen.is_empty() {
            return Err("give the session a title: /rename <title>".to_string());
        }
        self.name(id, &chosen)?;
        Ok(chosen)
    }

    fn named(&self, id: &str) -> Option<String> {
        let text = self.title(id)?;
        let line = text.lines().next()?.trim().to_string();
        (!line.is_empty()).then_some(line)
    }

    pub fn placed(&self, id: &str) -> Option<String> {
        let lines = self.spending(id);
        let place = lines
            .iter()
            .rev()
            .find(|line| text(line, RECORD) == PLACE)?;
        Some(text(place, ROOT).to_string())
    }

    pub fn list(&self, root: &str) -> Vec<Summary> {
        let mut ids = self.conversations();
        ids.retain(|id| safe(id).is_ok() && self.placed(id).as_deref() == Some(root));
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
        let lines = self.spending(id);
        let calls = lines.iter().filter(|line| line.get(RECORD).is_none());
        let at = |line: &Value| {
            line.get("at")
                .and_then(Value::as_f64)
                .map_or(0, |n| n as i64)
        };
        let called = calls.map(at).max();
        began.into_iter().chain(called).max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests;
