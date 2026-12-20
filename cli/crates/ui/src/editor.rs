use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use super::keys::Key;
use json::{Value, parse, write_string};

const HISTORY_ENTRIES: usize = 500;
const CONNECT: &str = "/provider";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub cursor: usize,
}

impl Line {
    pub fn of(text: &str) -> Line {
        Line {
            text: text.to_string(),
            cursor: text.len(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub name: String,
    pub description: String,
}

fn insert(line: &mut Line, text: &str) {
    line.text.insert_str(line.cursor, text);
    line.cursor += text.len();
}

fn remove(line: &mut Line, from: usize, to: usize) {
    line.text.replace_range(from..to, "");
    line.cursor = from;
}

fn previous(text: &str, cursor: usize) -> usize {
    text[..cursor]
        .char_indices()
        .next_back()
        .map_or(0, |(at, _)| at)
}

fn next(text: &str, cursor: usize) -> usize {
    text[cursor..]
        .chars()
        .next()
        .map_or(cursor, |c| cursor + c.len_utf8())
}

fn word_start(line: &Line) -> usize {
    let before = line.text[..line.cursor].trim_end();
    before.rfind([' ', '\n']).map_or(0, |at| at + 1)
}

fn word_end(line: &Line) -> usize {
    let after = &line.text[line.cursor..];
    let skipped = after.len() - after.trim_start().len();
    after[skipped..]
        .find([' ', '\n'])
        .map_or(line.text.len(), |at| line.cursor + skipped + at)
}

pub fn edit(line: &mut Line, key: &Key) -> bool {
    match key {
        Key::Text(text) => insert(line, text),
        Key::Newline => insert(line, "\n"),
        Key::Backspace if line.cursor > 0 => {
            let from = previous(&line.text, line.cursor);
            remove(line, from, line.cursor);
        }
        Key::Delete if line.cursor < line.text.len() => {
            let to = next(&line.text, line.cursor);
            remove(line, line.cursor, to);
        }
        Key::Left => line.cursor = previous(&line.text, line.cursor),
        Key::Right => line.cursor = next(&line.text, line.cursor),
        Key::WordLeft => line.cursor = word_start(line),
        Key::WordRight => line.cursor = word_end(line),
        Key::Home => line.cursor = 0,
        Key::End => line.cursor = line.text.len(),
        Key::KillBefore => remove(line, 0, line.cursor),
        Key::KillAfter => remove(line, line.cursor, line.text.len()),
        Key::KillWord => remove(line, word_start(line), line.cursor),
        _ => return false,
    }
    true
}

pub fn vertical(line: &mut Line, up: bool) -> bool {
    let start = line.text[..line.cursor].rfind('\n').map_or(0, |at| at + 1);
    let end = line.text[line.cursor..]
        .find('\n')
        .map_or(line.text.len(), |at| line.cursor + at);
    let column = line.text[start..line.cursor].chars().count();
    let (from, to) = if up {
        if start == 0 {
            return false;
        }
        let from = line.text[..start - 1].rfind('\n').map_or(0, |at| at + 1);
        (from, start - 1)
    } else {
        if end == line.text.len() {
            return false;
        }
        let to = line.text[end + 1..]
            .find('\n')
            .map_or(line.text.len(), |at| end + 1 + at);
        (end + 1, to)
    };
    let row = &line.text[from..to];
    line.cursor = from
        + row
            .char_indices()
            .nth(column)
            .map_or(row.len(), |(at, _)| at);
    true
}

#[derive(Debug, Default)]
pub struct History {
    entries: Vec<String>,
    index: usize,
    draft: String,
    file: Option<PathBuf>,
}

impl History {
    pub fn open(file: PathBuf) -> History {
        let text = fs::read_to_string(&file).unwrap_or_default();
        let mut entries: Vec<String> = text
            .lines()
            .filter_map(|line| match parse(line) {
                Ok(Value::String(entry)) => Some(entry),
                _ => None,
            })
            .collect();
        let skip = entries.len().saturating_sub(HISTORY_ENTRIES);
        entries.drain(..skip);
        History {
            index: entries.len(),
            entries,
            draft: String::new(),
            file: Some(file),
        }
    }

    pub fn add(&mut self, text: &str) -> Result<(), String> {
        let repeated = self.entries.last().map(String::as_str) == Some(text);
        let fresh = !text.is_empty() && !repeated && !carries_a_key(text);
        if fresh {
            self.entries.push(text.to_string());
        }
        self.index = self.entries.len();
        match &self.file {
            Some(file) if fresh => append_entry(file, text),
            _ => Ok(()),
        }
    }

    pub fn older(&mut self, current: &str) -> Option<String> {
        if self.index == 0 {
            return None;
        }
        if self.index == self.entries.len() {
            self.draft = current.to_string();
        }
        self.index -= 1;
        self.entries.get(self.index).cloned()
    }

    pub fn completing(&self, typed: &str) -> Option<&str> {
        self.entries
            .iter()
            .rev()
            .find(|entry| entry.len() > typed.len() && entry.starts_with(typed))
            .map(String::as_str)
    }

    pub fn newer(&mut self) -> Option<String> {
        if self.index >= self.entries.len() {
            return None;
        }
        self.index += 1;
        if self.index == self.entries.len() {
            Some(self.draft.clone())
        } else {
            self.entries.get(self.index).cloned()
        }
    }
}

fn carries_a_key(text: &str) -> bool {
    let mut words = text.split_whitespace();
    words.next() == Some(CONNECT) && words.nth(1).is_some()
}

fn append_entry(file: &PathBuf, text: &str) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| words::tr!("cannot create {}: {}", parent.display(), e))?;
    }
    let mut line = String::new();
    write_string(text, &mut line);
    line.push('\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut out| out.write_all(line.as_bytes()))
        .map_err(|e| words::tr!("cannot save input history to {}: {}", file.display(), e))
}

fn slash_typed(line: &str) -> Option<&str> {
    let typed = line.strip_prefix('/')?;
    typed
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        .then_some(typed)
}

pub fn menu_matches(line: &str, entries: &[MenuEntry]) -> Vec<usize> {
    let Some(typed) = slash_typed(line) else {
        return Vec::new();
    };
    let leading: Vec<usize> = (0..entries.len())
        .filter(|&i| entries[i].name.starts_with(typed))
        .collect();
    if !leading.is_empty() {
        return leading;
    }
    (0..entries.len())
        .filter(|&i| entries[i].name.contains(typed))
        .collect()
}

#[cfg(test)]
mod tests;
