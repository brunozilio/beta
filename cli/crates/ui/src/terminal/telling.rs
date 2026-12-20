use super::input_box::{EDGE, laid};
use super::{CURSOR_MARK, GUTTER, Terminal};
use crate::echo::Spot;
use crate::keys::Key;
use crate::theme::width;
use std::cell::Cell;
use std::io::Write;

#[derive(Default)]
pub(super) struct Telling {
    on: bool,
    taken: Cell<u64>,
    said: Option<(u64, Option<Spot>)>,
}

impl Telling {
    pub(super) fn took(&self, key: &Key) {
        if !matches!(key, Key::Resize { .. }) {
            self.taken.set(self.taken.get() + 1);
        }
    }

    pub(super) fn guessed(&self) -> Option<usize> {
        let (taken, spot) = self.said.filter(|_| self.on)?;
        (taken != self.taken.get()).then_some(spot?.row)
    }
}

fn alike(typed: &str, shown: &str) -> usize {
    typed
        .chars()
        .rev()
        .zip(shown.chars().rev())
        .take_while(|(typed, shown)| typed == shown && (' '..='~').contains(typed))
        .count()
}

impl<W: Write> Terminal<W> {
    pub fn echoed(&mut self) {
        self.titled.telling.on = true;
    }

    pub(super) fn marked(&mut self, codes: &mut String) {
        if !self.titled.telling.on {
            return;
        }
        let now = (self.titled.telling.taken.get(), self.spot());
        if codes.is_empty() && self.titled.telling.said == Some(now) {
            return;
        }
        codes.push_str(&crate::echo::mark(now.0, now.1));
        self.titled.telling.said = Some(now);
    }

    fn spot(&self) -> Option<Spot> {
        let (row, column) = self.cursor()?;
        if self.dialog.is_some() || !self.writes() {
            return None;
        }
        let shell = self.shell();
        let line = shell.as_ref().unwrap_or(&self.line);
        if line.cursor != line.text.len() {
            return None;
        }
        let columns = self.columns().saturating_sub(1 + EDGE);
        let (rows, at) = laid(line, &self.known, columns);
        let (at, used) = at?;
        let shown = rows.get(at)?.replace(CURSOR_MARK, "");
        (width(&shown) == used).then(|| Spot {
            row,
            column: column + GUTTER,
            room: columns.saturating_sub(used),
            left: alike(&line.text, &shown),
        })
    }
}

#[cfg(test)]
mod tests;
