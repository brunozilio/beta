use crate::editor::MenuEntry;
use crate::theme::Theme;
use crate::theme::width;
use std::ops::Range;
use sys::tr;

const TRAILING: &[char] = &[',', '.', ';', ':', '!', '?', ')', '"', '\''];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mention {
    File,
    Skill,
    Agent,
}

impl Mention {
    pub fn label(self) -> &'static str {
        match self {
            Mention::File => tr!("file"),
            Mention::Skill => tr!("skill"),
            Mention::Agent => tr!("agent"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    pub files: Vec<String>,
    pub skills: Vec<MenuEntry>,
    pub agents: Vec<MenuEntry>,
}

impl Known {
    pub fn kind(&self, name: &str) -> Option<Mention> {
        let named = |entries: &[MenuEntry]| entries.iter().any(|entry| entry.name == name);
        if named(&self.agents) {
            Some(Mention::Agent)
        } else if named(&self.skills) {
            Some(Mention::Skill)
        } else if self.files.iter().any(|path| path == name) {
            Some(Mention::File)
        } else {
            None
        }
    }

    pub fn found(&self, text: &str) -> Vec<(Mention, String)> {
        let mut found: Vec<(Mention, String)> = Vec::new();
        for (range, kind) in self.spans(text) {
            let name = text[range.start + 1..range.end].to_string();
            if !found.iter().any(|(_, seen)| *seen == name) {
                found.push((kind, name));
            }
        }
        found
    }

    fn spans(&self, text: &str) -> Vec<(Range<usize>, Mention)> {
        let mut spans = Vec::new();
        let mut start = None;
        for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
            if c.is_whitespace() {
                if let Some(begin) = start.take() {
                    spans.extend(self.span(text, begin, at));
                }
            } else if start.is_none() {
                start = Some(at);
            }
        }
        spans
    }

    fn span(&self, text: &str, begin: usize, end: usize) -> Option<(Range<usize>, Mention)> {
        let word = text[begin..end].strip_prefix('@')?;
        let kind = self.kind(word);
        let trimmed = word.trim_end_matches(TRAILING);
        let (kind, length) = match kind {
            Some(kind) => (kind, word.len()),
            None => (self.kind(trimmed)?, trimmed.len()),
        };
        Some((begin..begin + 1 + length, kind))
    }
}

pub fn paint(theme: &Theme, text: &str, known: &Known) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (range, kind) in known.spans(text) {
        out.push_str(&text[at..range.start]);
        out.push_str(&theme.mention(kind, &text[range.clone()]));
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}

pub fn chips(theme: &Theme, found: &[(Mention, String)], columns: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    let mut used = 0;
    for (kind, name) in found {
        let chip = theme.chip(*kind, name);
        let size = width(&chip);
        match rows.last_mut() {
            Some(row) if used + 2 + size <= columns => {
                row.push_str("  ");
                row.push_str(&chip);
                used += 2 + size;
            }
            _ => {
                rows.push(chip);
                used = size;
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests;
