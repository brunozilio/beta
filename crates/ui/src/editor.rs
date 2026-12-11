use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use super::keys::Key;
use json::{Value, parse, write_string};

const HISTORY_ENTRIES: usize = 500;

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
        let fresh = !text.is_empty() && self.entries.last().map(String::as_str) != Some(text);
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

fn append_entry(file: &PathBuf, text: &str) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| sys::tr!("cannot create {}: {}", parent.display(), e))?;
    }
    let mut line = String::new();
    write_string(text, &mut line);
    line.push('\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut out| out.write_all(line.as_bytes()))
        .map_err(|e| sys::tr!("cannot save input history to {}: {}", file.display(), e))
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
mod tests {
    use super::*;

    fn at(text: &str, cursor: usize) -> Line {
        Line {
            text: text.to_string(),
            cursor,
        }
    }

    fn entry(name: &str) -> MenuEntry {
        MenuEntry {
            name: name.to_string(),
            description: String::new(),
        }
    }

    #[test]
    fn word_keys_jump_over_spaces_to_the_word_edges() {
        let mut line = at("one  two three", 9);
        edit(&mut line, &Key::WordLeft);
        assert_eq!(line.cursor, 5);
        edit(&mut line, &Key::WordLeft);
        assert_eq!(line.cursor, 0);
        edit(&mut line, &Key::WordRight);
        assert_eq!(line.cursor, 3);
        edit(&mut line, &Key::WordRight);
        assert_eq!(line.cursor, 8);
        edit(&mut line, &Key::WordRight);
        edit(&mut line, &Key::WordRight);
        assert_eq!(line.cursor, 14);
    }

    #[test]
    fn up_and_down_move_between_rows_keeping_the_column() {
        let mut line = at("first\nab\nthird", 14);
        assert!(vertical(&mut line, true));
        assert_eq!(line.cursor, 8);
        assert!(vertical(&mut line, true));
        assert_eq!(line.cursor, 2);
        assert!(vertical(&mut line, false));
        assert_eq!(line.cursor, 8);
        assert!(vertical(&mut line, false));
        assert_eq!(line.cursor, 11);
    }

    #[test]
    fn up_on_the_first_row_and_down_on_the_last_leave_the_cursor() {
        let mut line = at("one\ntwo", 2);
        assert!(!vertical(&mut line, true));
        assert_eq!(line.cursor, 2);
        line.cursor = 6;
        assert!(!vertical(&mut line, false));
        assert_eq!(line.cursor, 6);
    }

    #[test]
    fn text_is_inserted_at_the_cursor() {
        let mut line = at("ac", 1);
        assert!(edit(&mut line, &Key::Text("b".to_string())));
        assert_eq!(line, at("abc", 2));
    }

    #[test]
    fn newline_key_inserts_a_line_break() {
        let mut line = Line::of("a");
        edit(&mut line, &Key::Newline);
        assert_eq!(line, at("a\n", 2));
    }

    #[test]
    fn backspace_and_delete_respect_the_edges() {
        let mut line = at("ab", 0);
        edit(&mut line, &Key::Backspace);
        edit(&mut line, &Key::Delete);
        assert_eq!(line, at("b", 0));
        edit(&mut line, &Key::Delete);
        assert_eq!(line, at("", 0));
    }

    #[test]
    fn cursor_moves_by_whole_characters() {
        let mut line = Line::of("aé");
        edit(&mut line, &Key::Left);
        assert_eq!(line.cursor, 1);
        edit(&mut line, &Key::Left);
        assert_eq!(line.cursor, 0);
        edit(&mut line, &Key::Left);
        assert_eq!(line.cursor, 0);
        edit(&mut line, &Key::Right);
        assert_eq!(line.cursor, 1);
        edit(&mut line, &Key::End);
        assert_eq!(line.cursor, 3);
        edit(&mut line, &Key::Home);
        assert_eq!(line.cursor, 0);
    }

    #[test]
    fn backspace_removes_a_whole_multibyte_character() {
        let mut line = Line::of("aé");
        edit(&mut line, &Key::Backspace);
        assert_eq!(line, at("a", 1));
    }

    #[test]
    fn kill_keys_cut_before_after_and_by_word() {
        let mut line = at("one two", 4);
        edit(&mut line, &Key::KillBefore);
        assert_eq!(line, at("two", 0));

        let mut line = at("one two", 3);
        edit(&mut line, &Key::KillAfter);
        assert_eq!(line, at("one", 3));

        let mut line = Line::of("one two  ");
        edit(&mut line, &Key::KillWord);
        assert_eq!(line, at("one ", 4));
    }

    #[test]
    fn unknown_keys_are_not_handled() {
        let mut line = Line::of("a");
        assert!(!edit(&mut line, &Key::Unknown));
        assert!(!edit(&mut line, &Key::Up));
        assert_eq!(line, Line::of("a"));
    }

    #[test]
    fn history_walks_back_and_forth_and_restores_the_draft() {
        let mut history = History::default();
        history.add("a").unwrap();
        history.add("b").unwrap();
        assert_eq!(history.older(""), Some("b".to_string()));
        assert_eq!(history.older("x"), Some("a".to_string()));
        assert_eq!(history.older("x"), None);
        assert_eq!(history.newer(), Some("b".to_string()));
        assert_eq!(history.newer(), Some(String::new()));
        assert_eq!(history.newer(), None);
    }

    #[test]
    fn history_skips_empty_and_repeated_entries() {
        let mut history = History::default();
        history.add("").unwrap();
        history.add("a").unwrap();
        history.add("a").unwrap();
        assert_eq!(history.older(""), Some("a".to_string()));
        assert_eq!(history.older(""), None);
    }

    #[test]
    fn history_completes_with_the_newest_longer_entry_that_starts_alike() {
        let mut history = History::default();
        for entry in ["!git status", "!git stash", "!ls", "!git st"] {
            history.add(entry).unwrap();
        }
        assert_eq!(history.completing("!git st"), Some("!git stash"));
        assert_eq!(history.completing("!l"), Some("!ls"));
        assert_eq!(history.completing("!ls"), None);
        assert_eq!(history.completing("!cargo"), None);
    }

    #[test]
    fn history_survives_a_restart_and_keeps_multiline_entries() {
        let dir = std::env::temp_dir().join(format!(
            "{}-history-{}",
            sys::brand::name(),
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("history.jsonl");
        let mut first = History::open(file.clone());
        first.add("one").unwrap();
        first.add("two\nlines").unwrap();
        first.add("two\nlines").unwrap();
        let mut second = History::open(file);
        assert_eq!(second.older(""), Some("two\nlines".to_string()));
        assert_eq!(second.older(""), Some("one".to_string()));
        assert_eq!(second.older(""), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn menu_lists_prefix_matches_then_substring_matches() {
        let entries = [entry("help"), entry("hello"), entry("exit")];
        assert_eq!(menu_matches("/he", &entries), vec![0, 1]);
        assert_eq!(menu_matches("/xit", &entries), vec![2]);
        assert_eq!(menu_matches("/", &entries), vec![0, 1, 2]);
    }

    #[test]
    fn menu_is_closed_for_text_that_is_not_a_command_name() {
        let entries = [entry("help")];
        assert!(menu_matches("hi", &entries).is_empty());
        assert!(menu_matches("/x y", &entries).is_empty());
        assert!(menu_matches("/He", &entries).is_empty());
        assert!(menu_matches("/help\n", &entries).is_empty());
    }
}
