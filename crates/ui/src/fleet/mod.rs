mod draw;

pub use draw::View;

use crate::editor::{Line, edit};
use crate::keys::Key;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    NeedsInput,
    Working,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Waiting,
    Working,
    Done,
    Failed,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub said: String,
    pub age: String,
    pub group: Group,
    pub mark: Mark,
    pub current: bool,
    pub live: bool,
    pub stoppable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Nothing,
    Close,
    Back,
    Open(String),
    Start(String),
    Reply { id: String, text: String },
    Remove(String),
}

#[derive(Debug, Default)]
pub struct Fleet {
    pub selected: Option<String>,
    pub line: Line,
    pub reply: Option<String>,
    pub flash: Option<String>,
}

impl Fleet {
    pub fn at(&self, rows: &[Row]) -> usize {
        let found = self
            .selected
            .as_ref()
            .and_then(|id| rows.iter().position(|row| &row.id == id));
        found.unwrap_or_default()
    }

    fn row<'a>(&self, rows: &'a [Row]) -> Option<&'a Row> {
        rows.get(self.at(rows))
    }

    fn select(&mut self, rows: &[Row], at: usize) {
        self.selected = rows.get(at).map(|row| row.id.clone());
    }

    pub fn key(&mut self, key: &Key, rows: &[Row]) -> Act {
        self.flash = None;
        let empty = self.line.text.is_empty();
        let at = self.at(rows);
        match key {
            Key::Up => self.select(rows, at.saturating_sub(1)),
            Key::Down => self.select(rows, (at + 1).min(rows.len().saturating_sub(1))),
            Key::Enter if !empty => return self.send(),
            Key::Enter => return self.enter(rows),
            Key::Right if empty => return self.enter(rows),
            Key::Left if empty && self.reply.is_none() => return Act::Back,
            Key::Escape => return self.escape(),
            Key::Interrupt if !empty => self.line = Line::default(),
            Key::Interrupt | Key::Eof => return Act::Close,
            Key::Text(text) if text == " " && empty && self.reply.is_none() => {
                return self.answer(rows);
            }
            Key::Remove => {
                return self
                    .row(rows)
                    .map_or(Act::Nothing, |row| Act::Remove(row.id.clone()));
            }
            other => {
                edit(&mut self.line, other);
            }
        }
        Act::Nothing
    }

    fn enter(&self, rows: &[Row]) -> Act {
        match self.row(rows) {
            Some(row) if row.current => Act::Close,
            Some(row) => Act::Open(row.id.clone()),
            None => Act::Nothing,
        }
    }

    fn answer(&mut self, rows: &[Row]) -> Act {
        match self.row(rows) {
            Some(row) if row.current => Act::Close,
            Some(row) => {
                self.reply = Some(row.id.clone());
                Act::Nothing
            }
            None => Act::Nothing,
        }
    }

    fn send(&mut self) -> Act {
        let text = std::mem::take(&mut self.line).text.trim().to_string();
        if text.is_empty() {
            return Act::Nothing;
        }
        match self.reply.take() {
            Some(id) => Act::Reply { id, text },
            None => Act::Start(text),
        }
    }

    fn escape(&mut self) -> Act {
        if !self.line.text.is_empty() {
            self.line = Line::default();
        } else if self.reply.take().is_none() {
            return Act::Back;
        }
        Act::Nothing
    }
}

#[cfg(test)]
mod tests;
