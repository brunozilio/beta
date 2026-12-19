use super::{Terminal, Watched};
use crate::dialog::Dialog;
use std::io::Write;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reviewed {
    Picked(usize),
    Told(String),
    Closed,
}

impl<W: Write> Terminal<W> {
    pub fn review(
        &mut self,
        pages: &[(String, String)],
        choices: &[&str],
        (tell, grace): (&str, Duration),
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Reviewed, String> {
        if !self.interactive || choices.is_empty() {
            return Ok(Reviewed::Closed);
        }
        let armed = self.armed(grace);
        self.drain();
        self.start()?;
        self.end_stream()?;
        self.dialog = Some(Dialog::review(&self.theme, pages, choices, tell).guarded(armed));
        self.refresh()?;
        let answer = self.dialog_answer(changed);
        let typed = self.dialog.as_ref().map(Dialog::picked).unwrap_or_default();
        self.drop_dialog();
        self.refresh()?;
        Ok(match answer? {
            Watched::Picked(at) if at < choices.len() => Reviewed::Picked(at),
            Watched::Picked(_) => typed
                .into_iter()
                .next()
                .map_or(Reviewed::Closed, Reviewed::Told),
            Watched::Closed | Watched::Changed => Reviewed::Closed,
        })
    }
}

#[cfg(test)]
mod tests;
