use super::Terminal;
use super::dialogs::Watched;
use crate::dialog::Dialog;
use std::io::Write;

impl<W: Write> Terminal<W> {
    pub fn turn(
        &mut self,
        title: &str,
        choices: &[&str],
        turns: &[bool],
    ) -> Result<Option<(usize, isize)>, String> {
        if !self.interactive || choices.is_empty() {
            return Ok(None);
        }
        self.start()?;
        self.end_stream()?;
        let mut dialog = Dialog::new(title, &[], choices)
            .searchable(Vec::new())
            .turning(turns);
        self.closed.restore(&mut dialog);
        self.dialog = Some(dialog);
        self.refresh()?;
        let answer = self.dialog_answer(&mut || false).map(Watched::picked);
        let turned = self.dialog.as_ref().map_or(0, |dialog| dialog.turned);
        self.close_dialog()?;
        Ok(answer?.map(|at| (at, turned)))
    }
}
