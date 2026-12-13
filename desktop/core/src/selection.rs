//! Selecting in the editor: by keyboard (shift with a move, select all) and
//! by mouse (a click places the cursor, a drag extends the selection).

use crate::draft::Draft;
use std::ops::Range;

impl Draft {
    /// The selected bytes, in order, when something is selected.
    pub fn selection(&self) -> Option<Range<usize>> {
        let anchor = self.anchor?;
        let range = anchor.min(self.cursor)..anchor.max(self.cursor);
        (!range.is_empty()).then_some(range)
    }

    pub fn selected(&self) -> Option<&str> {
        self.selection().map(|range| &self.text[range])
    }

    /// Moves the cursor with `step`; with `extend` the selection follows it,
    /// without it the selection is dropped.
    pub fn moving(&mut self, extend: bool, step: impl FnOnce(&mut Draft)) {
        match extend {
            true if self.anchor.is_none() => self.anchor = Some(self.cursor),
            true => {}
            false => self.anchor = None,
        }
        step(self);
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.cursor = self.text.len();
    }

    /// Removes the selected text; true when there was some.
    pub fn delete_selection(&mut self) -> bool {
        let Some(range) = self.selection() else {
            self.anchor = None;
            return false;
        };
        self.text.replace_range(range.clone(), "");
        self.cursor = range.start;
        self.anchor = None;
        true
    }

    /// The byte offset of a line and column (in chars), held inside the text.
    pub fn offset(&self, line: usize, column: usize) -> usize {
        let mut start = 0;
        for _ in 0..line {
            match self.text[start..].find('\n') {
                Some(at) => start += at + 1,
                None => return self.text.len(),
            }
        }
        let row = &self.text[start..];
        let row = &row[..row.find('\n').unwrap_or(row.len())];
        start
            + row
                .char_indices()
                .nth(column)
                .map_or(row.len(), |(at, _)| at)
    }

    /// A click: places the cursor, or extends the selection to it.
    pub fn place(&mut self, line: usize, column: usize, extend: bool) {
        let offset = self.offset(line, column);
        self.moving(extend, |draft| draft.cursor = offset);
    }
}

#[cfg(test)]
mod tests;
