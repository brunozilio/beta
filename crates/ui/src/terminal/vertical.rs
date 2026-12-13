use super::input_box::{EDGE, laid, shell_command};
use super::{Event, Terminal};
use crate::editor::Line;
use crate::mention::Known;
use crate::theme::SHELL;
use std::io::Write;

impl<W: Write> Terminal<W> {
    pub(super) fn row_up(&mut self) -> Option<Event> {
        match self.vertical(true) {
            Some(line) => self.line = line,
            None => {
                let found = self.history.older(&self.line.text);
                return self.recall(found);
            }
        }
        None
    }

    pub(super) fn row_down(&mut self) -> Option<Event> {
        match self.vertical(false) {
            Some(line) => self.line = line,
            None => {
                let found = self.history.newer();
                return self.recall(found);
            }
        }
        None
    }

    fn vertical(&self, up: bool) -> Option<Line> {
        let columns = self.columns().saturating_sub(1).saturating_sub(EDGE);
        let (view, offset) = match shell_command(&self.line) {
            Some(command) => (command, SHELL.len()),
            None => (self.line.clone(), 0),
        };
        let cursor = moved(&view, &self.known, columns, up)?;
        Some(Line {
            text: self.line.text.clone(),
            cursor: cursor + offset,
        })
    }
}

pub(super) fn moved(line: &Line, known: &Known, columns: usize, up: bool) -> Option<usize> {
    let (row, column) = laid(line, known, columns).1?;
    let placed = known.stops(&line.text).into_iter().filter_map(|stop| {
        let at = Line {
            text: line.text.clone(),
            cursor: stop,
        };
        Some((stop, laid(&at, known, columns).1?))
    });
    let beyond: Vec<(usize, (usize, usize))> = placed
        .filter(|(_, (other, _))| if up { *other < row } else { *other > row })
        .collect();
    let target = if up {
        beyond.iter().map(|(_, (other, _))| *other).max()?
    } else {
        beyond.iter().map(|(_, (other, _))| *other).min()?
    };
    beyond
        .into_iter()
        .filter(|(_, (other, _))| *other == target)
        .min_by_key(|(_, (_, at))| at.abs_diff(column))
        .map(|(stop, _)| stop)
}

#[cfg(test)]
mod tests;
