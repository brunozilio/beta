use super::safe;
use super::theme::clip;

pub const ENTER: &str = "\x1b[?1049h\x1b[?25l\x1b[?1000h\x1b[?1002h\x1b[?1006h\x1b[>1u";
pub const LEAVE: &str = "\x1b[<u\x1b[?1006l\x1b[?1002l\x1b[?1000l\x1b[?25h\x1b[?1049l";
const RESET: &str = "\x1b[0m";
const HIDE_CURSOR: &str = "\x1b[?25l";
const SHOW_CURSOR: &str = "\x1b[?25h";
pub(crate) const SYNC_ON: &str = "\x1b[?2026h";
pub(crate) const SYNC_OFF: &str = "\x1b[?2026l";

#[derive(Debug)]
pub struct Screen {
    columns: usize,
    rows: usize,
    shown: Vec<String>,
    cursor: Option<(usize, usize)>,
}

impl Screen {
    pub fn new(columns: usize, rows: usize) -> Screen {
        Screen {
            columns,
            rows,
            shown: Vec::new(),
            cursor: None,
        }
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn resize(&mut self, columns: usize, rows: usize) {
        if (columns, rows) != (self.columns, self.rows) {
            self.columns = columns;
            self.rows = rows;
            self.shown.clear();
        }
    }

    pub fn redraw(&mut self, columns: usize, rows: usize) {
        self.columns = columns;
        self.rows = rows;
        self.shown.clear();
        self.cursor = None;
    }

    pub fn forget(&mut self, row: usize) {
        if let Some(shown) = self.shown.get_mut(row) {
            *shown = "\n".to_string();
        }
    }

    pub fn render(&mut self, frame: &[String], cursor: Option<(usize, usize)>) -> String {
        let mut out = String::new();
        self.shown.resize(self.rows, "\n".to_string());
        for (row, shown) in self.shown.iter_mut().enumerate() {
            let line = frame
                .get(row)
                .map_or(String::new(), |l| clip(&safe::row(l), self.columns));
            if *shown != line {
                let reset = if line.contains('\x1b') { RESET } else { "" };
                out.push_str(&format!("\x1b[{};1H\x1b[2K{line}{reset}", row + 1));
                *shown = line;
            }
        }
        if out.is_empty() && cursor == self.cursor {
            return out;
        }
        self.cursor = cursor;
        let place = match cursor {
            Some((row, column)) => format!("\x1b[{};{}H{SHOW_CURSOR}", row + 1, column + 1),
            None => String::new(),
        };
        format!("{SYNC_ON}{HIDE_CURSOR}{out}{place}{SYNC_OFF}")
    }
}

#[cfg(test)]
mod tests;
