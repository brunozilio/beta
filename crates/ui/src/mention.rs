use crate::editor::{Line, MenuEntry};
use crate::keys::Key;
use crate::theme::Theme;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;
use words::tr;

const TRAILING: &[char] = &[',', '.', ';', ':', '!', '?', ')', '"', '\''];
const GAP: char = '\u{a0}';
const KINDS: [Mention; 5] = [
    Mention::Dir,
    Mention::File,
    Mention::Function,
    Mention::Agent,
    Mention::Skill,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mention {
    Dir,
    File,
    Function,
    Agent,
    Skill,
}

impl Mention {
    pub fn label(self) -> &'static str {
        match self {
            Mention::Dir => tr!("dir"),
            Mention::File => tr!("file"),
            Mention::Function => tr!("function"),
            Mention::Agent => tr!("agent"),
            Mention::Skill => tr!("skill"),
        }
    }
}

type Reader = dyn Fn(&str) -> Vec<String> + Send + Sync;

#[derive(Clone)]
pub struct Symbols(Arc<Reader>);

impl Symbols {
    pub fn new(read: impl Fn(&str) -> Vec<String> + Send + Sync + 'static) -> Symbols {
        Symbols(Arc::new(read))
    }

    pub fn of(&self, path: &str) -> Vec<String> {
        (self.0)(path)
    }
}

impl Default for Symbols {
    fn default() -> Symbols {
        Symbols::new(|_| Vec::new())
    }
}

impl fmt::Debug for Symbols {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Symbols")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    pub dirs: Vec<String>,
    pub files: Vec<String>,
    pub agents: Vec<MenuEntry>,
    pub skills: Vec<MenuEntry>,
}

impl Known {
    pub fn kind(&self, sigil: char, name: &str) -> Option<Mention> {
        match sigil {
            '@' => self
                .agents
                .iter()
                .any(|entry| entry.name == name)
                .then_some(Mention::Agent),
            '/' => self
                .skills
                .iter()
                .any(|entry| entry.name == name)
                .then_some(Mention::Skill),
            '#' => self.path(name),
            _ => None,
        }
    }

    fn path(&self, name: &str) -> Option<Mention> {
        if let Some((file, function)) = name.rsplit_once(':') {
            let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
            let named = !function.is_empty() && function.chars().all(word);
            let known = self.files.iter().any(|path| path == file);
            return (named && known).then_some(Mention::Function);
        }
        if self.dirs.iter().any(|path| path == name) {
            Some(Mention::Dir)
        } else if self.files.iter().any(|path| path == name) {
            Some(Mention::File)
        } else {
            None
        }
    }

    pub fn set_files(&mut self, files: Vec<String>) {
        let mut dirs = std::collections::BTreeSet::new();
        for path in &files {
            let mut at = 0;
            while let Some(slash) = path[at..].find('/') {
                at += slash + 1;
                dirs.insert(path[..at].to_string());
            }
        }
        self.dirs = dirs.into_iter().collect();
        self.files = files;
    }

    pub fn shown(&self, text: &str) -> String {
        self.shown_at(text, None)
    }

    pub fn shown_at(&self, text: &str, cursor: Option<(usize, char)>) -> String {
        let inside =
            |range: &Range<usize>| cursor.is_some_and(|(at, _)| range.start < at && at < range.end);
        let mut out = String::with_capacity(text.len());
        let mut mark = cursor;
        let mut at = 0;
        for (range, kind) in self.spans(text) {
            if inside(&range) {
                continue;
            }
            plain(&mut out, text, at..range.start, &mut mark);
            out.push_str(&raw(kind, &text[range.start + 1..range.end]));
            at = range.end;
        }
        plain(&mut out, text, at..text.len(), &mut mark);
        out
    }

    pub fn stops(&self, text: &str) -> Vec<usize> {
        let spans = self.spans(text);
        text.char_indices()
            .map(|(at, _)| at)
            .chain([text.len()])
            .filter(|at| {
                !spans
                    .iter()
                    .any(|(range, _)| range.start < *at && *at < range.end)
            })
            .collect()
    }

    pub fn step(&self, line: &Line, key: &Key) -> Option<Line> {
        let spans = self.spans(&line.text).into_iter().map(|(range, _)| range);
        let mut ending = spans.clone().filter(|range| range.end == line.cursor);
        let mut starting = spans.filter(|range| range.start == line.cursor);
        let (text, cursor) = match key {
            Key::Backspace => cut(&line.text, ending.next()?),
            Key::Delete => cut(&line.text, starting.next()?),
            Key::Left => (line.text.clone(), ending.next()?.start),
            Key::Right => (line.text.clone(), starting.next()?.end),
            _ => return None,
        };
        Some(Line { text, cursor })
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
        let sigil = text[begin..].chars().next()?;
        let word = text[begin..end].strip_prefix(['@', '#', '/'])?;
        let trimmed = word.trim_end_matches(TRAILING);
        let (kind, length) = match self.kind(sigil, word) {
            Some(kind) => (kind, word.len()),
            None => (self.kind(sigil, trimmed)?, trimmed.len()),
        };
        Some((begin..begin + 1 + length, kind))
    }
}

fn plain(out: &mut String, text: &str, range: Range<usize>, mark: &mut Option<(usize, char)>) {
    match *mark {
        Some((at, sign)) if range.contains(&at) || range.end == at => {
            out.push_str(&text[range.start..at]);
            out.push(sign);
            out.push_str(&text[at..range.end]);
            *mark = None;
        }
        _ => out.push_str(&text[range]),
    }
}

fn cut(text: &str, range: Range<usize>) -> (String, usize) {
    let mut text = text.to_string();
    text.replace_range(range.clone(), "");
    (text, range.start)
}

fn raw(kind: Mention, name: &str) -> String {
    format!("{GAP}{}{GAP}{GAP}{}{GAP}", kind.label(), short(name))
}

fn short(name: &str) -> &str {
    let path = name.split_once(':').map_or(name, |(path, _)| path);
    let folder = path.trim_end_matches('/');
    &name[folder.rfind('/').map_or(0, |at| at + 1)..]
}

pub fn spaced(rows: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for row in rows {
        if out.last().is_some_and(|above| chipped(above)) && chipped(&row) {
            out.push(String::new());
        }
        out.push(row);
    }
    out
}

fn chipped(row: &str) -> bool {
    row.match_indices(GAP)
        .any(|(at, _)| chip_at(&row[at..]).is_some())
}

pub fn paint(theme: &Theme, row: &str) -> String {
    let mut out = String::with_capacity(row.len());
    let mut rest = row;
    while let Some(at) = rest.find(GAP) {
        out.push_str(&rest[..at]);
        match chip_at(&rest[at..]) {
            Some((kind, name, used)) => {
                out.push_str(&theme.chip(kind, name));
                rest = &rest[at + used..];
            }
            None => {
                out.push(GAP);
                rest = &rest[at + GAP.len_utf8()..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn chip_at(text: &str) -> Option<(Mention, &str, usize)> {
    let body = text.strip_prefix(GAP)?;
    let (label, after) = body.split_once(GAP)?;
    let kind = KINDS.into_iter().find(|kind| kind.label() == label)?;
    let after = after.strip_prefix(GAP)?;
    let (name, _) = after.split_once(GAP)?;
    if name.is_empty() || name.contains(char::is_whitespace) {
        return None;
    }
    let used = text.len() - after.len() + name.len() + GAP.len_utf8();
    Some((kind, name, used))
}

#[cfg(test)]
mod tests;
