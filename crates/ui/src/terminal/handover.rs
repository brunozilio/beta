use super::reader::settle;
use super::{ASK_BACKGROUND, PASTE_OFF, PASTE_ON, Terminal};
use crate::screen::{ENTER, LEAVE};
use crate::tty;
use std::io::Write;
use std::sync::atomic::Ordering;

impl<W: Write> Terminal<W> {
    pub fn hand_over(&mut self, work: &mut dyn FnMut()) -> Result<(), String> {
        if self.mirror || self.keys.is_none() {
            work();
            return Ok(());
        }
        self.paused.store(true, Ordering::SeqCst);
        settle();
        self.emit(&format!("{PASTE_OFF}{LEAVE}"))?;
        self.raw = None;
        work();
        self.raw = Some(tty::enter_raw()?);
        self.emit(&format!("{ENTER}{PASTE_ON}{ASK_BACKGROUND}"))?;
        self.paused.store(false, Ordering::SeqCst);
        let (columns, rows) = tty::size();
        self.screen.redraw(columns, rows);
        self.refresh()
    }
}

#[cfg(test)]
mod tests {
    use super::Terminal;

    #[test]
    fn without_a_live_screen_the_work_simply_runs_and_nothing_is_drawn() {
        let mut terminal = Terminal::new(Vec::new(), Vec::new(), false);
        let mut ran = false;
        terminal.hand_over(&mut || ran = true).unwrap();
        assert!(ran);
    }
}
