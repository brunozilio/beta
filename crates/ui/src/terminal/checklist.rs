use super::Terminal;
use super::dialogs::Watched;
use crate::dialog::Dialog;
use std::io::Write;

pub struct Checked {
    pub button: usize,
    pub picked: Vec<String>,
}

impl<W: Write> Terminal<W> {
    pub fn checklist(
        &mut self,
        title: &str,
        body: &[&str],
        items: &[&str],
        buttons: &[&str],
    ) -> Result<Option<Checked>, String> {
        if !self.interactive || items.is_empty() || buttons.is_empty() {
            return Ok(None);
        }
        self.start()?;
        self.end_stream()?;
        self.dialog = Some(Dialog::checklist(title, body, items, buttons));
        self.refresh()?;
        let answer = self.dialog_answer(&mut || false);
        let picked = self.dialog.as_ref().map(Dialog::picked);
        self.close_dialog()?;
        let button = match answer? {
            Watched::Picked(at) => at.checked_sub(items.len()),
            Watched::Closed | Watched::Changed => None,
        };
        Ok(button
            .zip(picked)
            .map(|(button, picked)| Checked { button, picked }))
    }
}
