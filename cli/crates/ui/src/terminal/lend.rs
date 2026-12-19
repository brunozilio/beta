use super::{GUTTER, Input, Terminal};
use crate::keys::Key;
use crate::tty;
use std::io::Write;
use std::time::Duration;

const CLEAR: &str = "\x1b[2J\x1b[H";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lent {
    Key(Key),
    Idle,
    Closed,
}

impl<W: Write> Terminal<W> {
    pub fn lend(&mut self) -> Result<(usize, usize), String> {
        self.start()?;
        self.held = true;
        self.emit(CLEAR)?;
        let (columns, rows) = self.lent_size();
        self.screen.redraw(columns, rows);
        Ok((columns, rows))
    }

    pub fn lent_room(&self) -> (usize, usize) {
        let (columns, rows) = self.lent_size();
        (columns.saturating_sub(GUTTER).max(1), rows)
    }

    pub fn lent_draw(
        &mut self,
        frame: &[String],
        cursor: Option<(usize, usize)>,
    ) -> Result<(), String> {
        let (columns, rows) = self.lent_size();
        self.screen.resize(columns, rows);
        let pad = " ".repeat(GUTTER);
        let padded: Vec<String> = frame.iter().map(|row| format!("{pad}{row}")).collect();
        let cursor = cursor.map(|(row, column)| (row, column + GUTTER));
        let codes = self.screen.render(&padded, cursor);
        if codes.is_empty() {
            return Ok(());
        }
        self.emit(&codes)
    }

    pub fn lent_size(&self) -> (usize, usize) {
        if self.mirror || !self.interactive {
            (self.screen.columns(), self.screen.rows())
        } else {
            tty::size()
        }
    }

    pub fn lent_write(&mut self, codes: &str) -> Result<(), String> {
        self.emit(codes)
    }

    pub fn lent_input(&mut self, wait: Duration) -> Lent {
        match self.receive(wait) {
            Input::Key(key) => {
                if let Key::Background { light } = key {
                    self.shade(light);
                }
                Lent::Key(key)
            }
            Input::Closed => Lent::Closed,
            Input::Idle => Lent::Idle,
        }
    }

    pub fn lent_key(&mut self, wait: Duration) -> Option<Key> {
        match self.lent_input(wait) {
            Lent::Key(key) => Some(key),
            Lent::Closed => Some(Key::Eof),
            Lent::Idle => None,
        }
    }

    pub fn take_back(&mut self) -> Result<(), String> {
        self.held = false;
        self.emit(CLEAR)?;
        let (columns, rows) = self.lent_size();
        self.screen.redraw(columns, rows);
        self.refresh()
    }
}

#[cfg(test)]
mod tests;
