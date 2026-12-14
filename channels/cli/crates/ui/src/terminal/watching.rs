use super::Terminal;
use crate::dialog::Dialog;
use std::io::Write;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watched {
    Picked(usize),
    Closed,
    Changed,
}

impl<W: Write> Terminal<W> {
    pub fn watch(
        &mut self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Watched, String> {
        self.watching(Dialog::new(title, body, choices), changed)
    }

    pub fn watch_scrolled(
        &mut self,
        title: &str,
        body: &[&str],
        (lines, height): (Range<usize>, usize),
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Watched, String> {
        let dialog = Dialog::new(title, body, choices).scrolling(lines, height);
        self.watching(dialog, changed)
    }

    fn watching(
        &mut self,
        dialog: Dialog,
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Watched, String> {
        if !self.interactive || dialog.choices.is_empty() {
            return Ok(Watched::Closed);
        }
        self.start()?;
        self.end_stream()?;
        self.dialog = Some(dialog);
        self.refresh()?;
        let answer = self.dialog_answer(changed);
        self.close_dialog()?;
        answer
    }
}
