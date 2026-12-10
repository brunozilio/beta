use super::{GUTTER, Input, Terminal};
use crate::keys::Key;
use crate::tty;
use std::io::Write;
use std::time::Duration;

const CLEAR: &str = "\x1b[2J\x1b[H";

impl<W: Write> Terminal<W> {
    pub fn lend(&mut self) -> Result<(usize, usize), String> {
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

    pub fn lent_key(&self, wait: Duration) -> Option<Key> {
        match self.receive(wait) {
            Input::Key(key) => Some(key),
            Input::Closed => Some(Key::Eof),
            Input::Idle => None,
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
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn a_lent_screen_draws_nothing_of_its_own_and_is_drawn_whole_when_taken_back() {
        let (keys, typed) = channel();
        let mut term = Terminal::mirror(Vec::new(), 40, 10, typed);
        term.refresh().unwrap();
        assert_eq!(term.lend().unwrap(), (40, 10));
        term.out.clear();
        term.refresh().unwrap();
        assert!(term.out.is_empty());
        term.lent_write("frame").unwrap();
        keys.send(Key::Text("a".into())).unwrap();
        assert_eq!(term.lent_key(Duration::ZERO), Some(Key::Text("a".into())));
        assert_eq!(term.lent_key(Duration::ZERO), None);
        term.out.clear();
        term.take_back().unwrap();
        let drawn = String::from_utf8_lossy(&term.out).to_string();
        assert!(drawn.starts_with(CLEAR) && drawn.contains("\x1b[1;1H"));
    }
}
