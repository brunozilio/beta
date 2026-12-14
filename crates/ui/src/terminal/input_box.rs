use super::scanner::scanner;
use super::{CURSOR_MARK, Event, INPUT_ROWS, MENU_ROWS, Terminal};
use crate::editor::Line;
use crate::editor::MenuEntry;
use crate::keys::Key;
use crate::mention;
use crate::mention::Known;
use crate::safe;
use crate::theme;
use crate::theme::{POINTER, SHELL};
use crate::theme::{Theme, Tone};
use std::io::Write;
use words::tr;

impl<W: Write> Terminal<W> {
    pub(super) fn input_box(&self) -> Vec<String> {
        self.input().0
    }

    pub(super) fn input(&self) -> (Vec<String>, Option<(usize, usize)>) {
        let columns = self.columns().saturating_sub(1);
        let empty = self.line.text.is_empty();
        let placeholder = if let Some(text) = self.placeholder().filter(|_| empty) {
            self.theme.dim(&format!(" {text}"))
        } else if empty && self.turn.is_some() {
            String::new()
        } else if empty && !self.suggestion.is_empty() {
            let ghost = format!("{}  {}", self.suggestion, tr!("tab to use"));
            self.theme.dim(&format!(
                " {}",
                theme::clip(&ghost, columns.saturating_sub(9))
            ))
        } else {
            self.inline_ghost(columns)
        };
        let shell = self.shell();
        let (line, tone) = match &shell {
            Some(command) => (command, Tone::Shell),
            None => (&self.line, Tone::Dim),
        };
        let (mut framed, at) =
            composer(&self.theme, line, &self.known, &placeholder, columns, tone);
        if let Some(top) = framed.first_mut() {
            *top = self.titled(top);
        }
        if self.model.is_empty() {
            return (framed, at);
        }
        framed.insert(0, self.model_row(columns));
        (framed, at.map(|(row, column)| (row + 1, column)))
    }

    fn model_row(&self, columns: usize) -> String {
        if self.viewed().is_some() || columns < 12 {
            return String::new();
        }
        let label = theme::clip(&self.model, columns.saturating_sub(4));
        theme::spread("", &format!("{}  ", self.theme.dim(&label)), columns)
    }

    pub(super) fn shell(&self) -> Option<Line> {
        self.viewed()
            .is_none()
            .then(|| shell_command(&self.line))
            .flatten()
    }

    pub(super) fn footer(&self) -> String {
        if let Some(hint) = self.select_hint() {
            return hint;
        }
        let pill = self.pill_shown();
        let mode = match self.modes.get(self.mode) {
            _ if self.shell().is_some() => Some(format!(
                "{} {}",
                self.theme.shell(tr!("Shell")),
                self.theme.dim(tr!("(tab turns words into a command)"))
            )),
            Some((name, footer)) if self.mode > 0 => {
                Some(self.theme.mode(name, &theme::drawable(words::tr(footer))))
            }
            _ => None,
        };
        let busy = self.turn.as_ref().map(|turn| {
            let scan = scanner(&self.theme, turn.started.elapsed(), self.motion);
            format!("{scan}  esc {}", self.theme.dim(tr!("interrupt")))
        });
        let parts: Vec<String> = busy.into_iter().chain(mode).chain(pill).collect();
        let left = format!("  {}", parts.join(&self.theme.dim(" · ")));
        let right = self.theme.dim(&format!("{}  ", self.hint));
        theme::spread(&left, &right, self.columns().saturating_sub(1))
    }

    pub(super) fn menu_block(&self) -> Vec<String> {
        let Some(found) = self.completion() else {
            return Vec::new();
        };
        let rule = "─".repeat(self.columns().saturating_sub(1));
        let mut lines = vec![self.theme.dim(&rule)];
        lines.extend(self.menu_lines(&found.entries));
        lines
    }

    pub(super) fn menu_tapped(&mut self, key: &Key) -> Option<Option<Event>> {
        let row = self.tapped_row(key)?;
        let found = self.completion()?;
        let end = self
            .screen
            .rows()
            .saturating_sub(self.input_box().len() + self.under_input());
        let window = theme::window_around(found.entries.len(), self.menu_index, MENU_ROWS);
        let first = end.checked_sub(window.len())?;
        let at = row.checked_sub(first).filter(|at| *at < window.len())?;
        self.selection = None;
        self.menu_index = window.start + at;
        Some(self.menu_key(&found, &Key::Enter))
    }

    pub(super) fn menu_lines(&self, entries: &[MenuEntry]) -> Vec<String> {
        let window = theme::window_around(entries.len(), self.menu_index, MENU_ROWS);
        let widest = window
            .clone()
            .map(|row| theme::width(&entries[row].name))
            .max()
            .unwrap_or(0);
        let column = widest.clamp(23, (self.columns() / 2).max(23));
        let room = self.columns().saturating_sub(column + 7).max(10);
        window
            .map(|row| {
                let entry = &entries[row];
                let name = theme::pad(&entry.name, column);
                let about = theme::clip(&entry.description, room);
                if row == self.menu_index {
                    let text = format!("{POINTER} {name} {about}");
                    self.theme.accent(&self.theme.bold(&text))
                } else {
                    format!("  {name} {}", self.theme.dim(&about))
                }
            })
            .collect()
    }
}

pub(crate) fn shell_command(line: &Line) -> Option<Line> {
    let text = line.text.strip_prefix(SHELL)?;
    Some(Line {
        text: text.to_string(),
        cursor: line.cursor.saturating_sub(SHELL.len()),
    })
}

pub(crate) fn composer(
    theme: &Theme,
    line: &Line,
    known: &Known,
    placeholder: &str,
    columns: usize,
    tone: Tone,
) -> (Vec<String>, Option<(usize, usize)>) {
    let (rows, at) = editor_rows(line, known, columns.saturating_sub(EDGE));
    let pointer = match tone {
        Tone::Shell => theme.shell(&theme.bold(SHELL)),
        Tone::Dim | Tone::Accent => theme.accent(&theme.bold(POINTER)),
    };
    let lines: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let marker = if index == 0 {
                pointer.clone()
            } else {
                " ".to_string()
            };
            format!("{marker} {}{placeholder}", mention::paint(theme, row))
        })
        .collect();
    let framed = theme::frame(theme, &lines, columns, tone);
    (framed, at.map(|(row, column)| (row + 1, column + 4)))
}

pub(super) const EDGE: usize = 6;

pub(super) fn laid(
    line: &Line,
    known: &Known,
    columns: usize,
) -> (Vec<String>, Option<(usize, usize)>) {
    let shown: String = known
        .shown_at(&line.text, Some((line.cursor, CURSOR_MARK)))
        .chars()
        .map(|c| match c {
            '\n' | CURSOR_MARK => c,
            other => safe::glyph(other),
        })
        .collect();
    let rows = mention::spaced(shown.split('\n').flat_map(|row| theme::wrap(row, columns)));
    let at = rows.iter().enumerate().find_map(|(index, row)| {
        let before = &row[..row.find(CURSOR_MARK)?];
        Some((index, theme::width(before)))
    });
    (rows, at)
}

fn editor_rows(
    line: &Line,
    known: &Known,
    columns: usize,
) -> (Vec<String>, Option<(usize, usize)>) {
    let (rows, at) = laid(line, known, columns);
    let start = rows.len().saturating_sub(INPUT_ROWS);
    let at = at.and_then(|(row, column)| Some((row.checked_sub(start)?, column)));
    let shown = rows
        .iter()
        .skip(start)
        .map(|row| row.replace(CURSOR_MARK, ""))
        .collect();
    (shown, at)
}

#[cfg(test)]
mod tests;
