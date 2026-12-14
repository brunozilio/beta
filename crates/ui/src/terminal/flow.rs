use super::{TEXT_INDENT, Terminal, prefix};
use crate::markdown::Markdown;
use crate::safe;
use crate::theme::{self, Theme};
use std::io::Write;
use std::sync::Arc;

pub type Laid = Arc<dyn Fn(usize) -> String + Send + Sync>;

pub(super) enum Source {
    Text(String),
    Laid(Laid),
    Said { text: String, thinking: bool },
    Thought { title: String, text: String },
}

pub(super) struct Entry {
    pub(super) source: Source,
    pub(super) rows: usize,
}

#[derive(Default)]
pub(super) struct Flow {
    pub(super) entries: Vec<Entry>,
    pub(super) columns: usize,
    pub(super) dumped: usize,
}

pub(super) struct Flowed {
    pub(super) rows: Vec<String>,
    pub(super) partial: String,
    pub(super) markdown: Markdown,
    pub(super) first: bool,
}

pub(super) fn said(
    theme: &Theme,
    markdown: &mut Markdown,
    first: &mut bool,
    thinking: bool,
    row: &str,
) -> Option<String> {
    let rendered = if thinking {
        Some(theme.thought(row))
    } else {
        markdown.line(theme, row)
    };
    let line = format!("{}{}", prefix(*first), rendered?);
    *first = false;
    Some(safe::styled(&line))
}

pub(super) fn hung(text: &str, columns: usize) -> Vec<String> {
    text.split('\n')
        .flat_map(|row| theme::hang(row, columns))
        .collect()
}

pub(super) fn flow(theme: &Theme, text: &str, thinking: bool, columns: usize) -> Flowed {
    let room = columns.saturating_sub(TEXT_INDENT).max(1);
    let mut wrapped: Vec<String> = text
        .split('\n')
        .flat_map(|row| theme::wrap(row, room))
        .collect();
    let mut flowed = Flowed {
        rows: Vec::new(),
        partial: wrapped.pop().unwrap_or_default(),
        markdown: Markdown::new(),
        first: !thinking,
    };
    for row in &wrapped {
        flowed.commit(theme, thinking, row, columns);
    }
    flowed
}

impl Flowed {
    fn commit(&mut self, theme: &Theme, thinking: bool, row: &str, columns: usize) {
        let line = said(theme, &mut self.markdown, &mut self.first, thinking, row);
        if let Some(line) = line {
            self.rows.extend(hung(&line, columns));
        }
    }

    fn closed(mut self, theme: &Theme, thinking: bool, columns: usize) -> Vec<String> {
        let partial = std::mem::take(&mut self.partial);
        if !partial.is_empty() {
            self.commit(theme, thinking, &partial, columns);
        }
        self.rows
    }
}

impl Source {
    pub(super) fn text(text: &str) -> Source {
        Source::Text(safe::styled(text))
    }

    pub(super) fn plain(&self, theme: &Theme, columns: usize) -> String {
        match self {
            Source::Text(text) => text.clone(),
            Source::Laid(laid) => safe::styled(&laid(columns)),
            Source::Said { .. } | Source::Thought { .. } => self.rows(theme, columns).join("\n"),
        }
    }

    pub(super) fn rows(&self, theme: &Theme, columns: usize) -> Vec<String> {
        match self {
            Source::Text(_) | Source::Laid(_) => hung(&self.plain(theme, columns), columns),
            Source::Said { text, thinking } => {
                flow(theme, text, *thinking, columns).closed(theme, *thinking, columns)
            }
            Source::Thought { title, text } => {
                let mut rows = hung(&theme.thought(title), columns);
                rows.extend(flow(theme, text, true, columns).closed(theme, true, columns));
                rows
            }
        }
    }
}

impl<W: Write> Terminal<W> {
    pub(super) fn row_of(&self, entry: usize) -> usize {
        let from = entry.min(self.flow.entries.len());
        let below: usize = self.flow.entries[from..].iter().map(|each| each.rows).sum();
        self.transcript.len() - below
    }

    pub(super) fn add(&mut self, source: Source) -> Result<(), String> {
        let columns = self.columns();
        if !self.interactive {
            return self.emit(&format!("{}\n", source.plain(&self.theme, columns)));
        }
        let plain = match self.keys {
            Some(_) => None,
            None => Some(source.plain(&self.theme, columns)),
        };
        self.insert(self.flow.entries.len(), source);
        let Some(plain) = plain else {
            return Ok(());
        };
        self.flow.dumped = self.flow.entries.len();
        self.emit(&format!("{plain}\n"))
    }

    pub(super) fn insert(&mut self, at: usize, source: Source) {
        let at = at.min(self.flow.entries.len());
        let rows = source.rows(&self.theme, self.columns());
        let row = self.row_of(at);
        self.changed(0, rows.len());
        let entry = Entry {
            source,
            rows: rows.len(),
        };
        self.flow.entries.insert(at, entry);
        self.transcript.splice(row..row, rows);
    }

    pub(super) fn replace(&mut self, at: usize, source: Source) {
        let Some(old) = self.flow.entries.get(at).map(|entry| entry.rows) else {
            return;
        };
        let rows = source.rows(&self.theme, self.columns());
        let row = self.row_of(at);
        self.changed(old, rows.len());
        self.flow.entries[at] = Entry {
            source,
            rows: rows.len(),
        };
        self.transcript.splice(row..row + old, rows);
    }

    pub(super) fn cut(&mut self, at: usize) {
        let row = self.row_of(at);
        self.scroll = self.scroll.saturating_sub(self.transcript.len() - row);
        self.transcript.truncate(row);
        self.flow.entries.truncate(at);
    }

    pub(super) fn grow(&mut self, line: &str) -> Result<(), String> {
        if !self.interactive {
            return self.emit(&format!("{line}\n"));
        }
        let columns = self.columns();
        let speaking = self.stream.at + 2 == self.flow.entries.len();
        let Some(entry) = self.flow.entries.last_mut().filter(|_| speaking) else {
            return self.add(Source::Text(line.to_string()));
        };
        let rows = hung(line, columns);
        entry.rows += rows.len();
        self.changed(0, rows.len());
        self.transcript.extend(rows);
        if self.keys.is_some() {
            return Ok(());
        }
        self.flow.dumped = self.flow.entries.len();
        self.emit(&format!("{line}\n"))
    }

    fn changed(&mut self, removed: usize, added: usize) {
        if self.scroll > 0 {
            self.scroll = (self.scroll + added).saturating_sub(removed);
        }
    }

    pub(super) fn reflow(&mut self) {
        let columns = self.columns();
        if columns == self.flow.columns {
            return;
        }
        self.flow.columns = columns;
        let anchor = self.anchor();
        let open = self.stream.open.then_some(self.stream.at + 1);
        let mut transcript = Vec::with_capacity(self.transcript.len());
        for (at, entry) in self.flow.entries.iter_mut().enumerate() {
            let rows = match &entry.source {
                Source::Said { text, thinking } if open == Some(at) => {
                    let flowed = flow(&self.theme, text, *thinking, columns);
                    self.stream.partial = flowed.partial;
                    self.stream.markdown = flowed.markdown;
                    self.stream.first = flowed.first;
                    flowed.rows
                }
                source => source.rows(&self.theme, columns),
            };
            entry.rows = rows.len();
            transcript.extend(rows);
        }
        self.transcript = transcript;
        self.selection = None;
        self.scroll = anchor.map_or(0, |(entry, below)| {
            let rows = self.flow.entries.get(entry).map_or(0, |each| each.rows);
            let bottom = self.row_of(entry + 1) - below.min(rows.saturating_sub(1));
            self.transcript.len() - bottom
        });
    }

    fn anchor(&self) -> Option<(usize, usize)> {
        if self.scroll == 0 {
            return None;
        }
        let bottom = self.transcript.len().saturating_sub(self.scroll);
        let mut end = 0;
        for (at, entry) in self.flow.entries.iter().enumerate() {
            end += entry.rows;
            if end >= bottom {
                return Some((at, end - bottom));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests;
