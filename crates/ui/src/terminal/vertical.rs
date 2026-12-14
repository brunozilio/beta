use super::input_box::{EDGE, shell_command};
use super::{Event, Terminal};
use crate::editor::Line;
use crate::mention::Known;
use crate::theme;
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

type Place = (usize, (usize, usize));

pub(super) fn moved(line: &Line, known: &Known, columns: usize, up: bool) -> Option<usize> {
    let placed = places(&line.text, known, columns);
    let (_, (row, column)) = *placed.iter().find(|(stop, _)| *stop == line.cursor)?;
    let beyond = placed
        .iter()
        .filter(|(_, (other, _))| if up { *other < row } else { *other > row });
    let target = if up {
        beyond.clone().map(|(_, (other, _))| *other).max()?
    } else {
        beyond.clone().map(|(_, (other, _))| *other).min()?
    };
    beyond
        .filter(|(_, (other, _))| *other == target)
        .min_by_key(|(_, (_, at))| at.abs_diff(column))
        .map(|(stop, _)| *stop)
}

fn places(text: &str, known: &Known, columns: usize) -> Vec<Place> {
    let shown = known.shown(text);
    let rows = row_starts(&shown, columns);
    let mut row = 0;
    marks(text, known)
        .into_iter()
        .map(|(stop, at)| {
            while rows.get(row + 1).is_some_and(|(first, _)| *first <= at) {
                row += 1;
            }
            let column = rows.get(row).map_or(0, |(first, cells)| {
                let inside = (at - first).min(cells.len().saturating_sub(1));
                cells.get(inside).copied().unwrap_or(0)
            });
            (stop, (row, column))
        })
        .collect()
}

fn marks(text: &str, known: &Known) -> Vec<(usize, usize)> {
    let stops = known.stops(text);
    let mut at = 0;
    let mut marks = Vec::with_capacity(stops.len());
    for (index, stop) in stops.iter().enumerate() {
        marks.push((*stop, at));
        let piece = &text[*stop..stops.get(index + 1).copied().unwrap_or(*stop)];
        at += match piece.chars().nth(1) {
            Some(_) => known.shown(piece).chars().count(),
            None => piece.chars().count(),
        };
    }
    marks
}

fn row_starts(shown: &str, columns: usize) -> Vec<(usize, Vec<usize>)> {
    let mut rows = Vec::new();
    let mut start = 0;
    for line in shown.split('\n') {
        let chars: Vec<char> = line.chars().collect();
        let wrapped = theme::wrap(line, columns);
        let mut offset = 0;
        for (index, row) in wrapped.iter().enumerate() {
            rows.push((start + offset, edges(row)));
            offset += row.chars().count();
            if index + 1 < wrapped.len() && chars.get(offset) == Some(&' ') {
                offset += 1;
            }
        }
        start += chars.len() + 1;
    }
    rows
}

fn edges(row: &str) -> Vec<usize> {
    let mut at = 0;
    let mut edges = vec![0];
    for c in row.chars() {
        at += theme::width(c.encode_utf8(&mut [0; 4]));
        edges.push(at);
    }
    edges
}

#[cfg(test)]
mod tests;
