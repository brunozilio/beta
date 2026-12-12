use super::{Terminal, Watched};
use crate::dialog::Dialog;
use std::io::Write;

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
        tell: &str,
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Reviewed, String> {
        if !self.interactive || choices.is_empty() {
            return Ok(Reviewed::Closed);
        }
        self.start()?;
        self.end_stream()?;
        self.dialog = Some(Dialog::review(&self.theme, pages, choices, tell));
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
mod tests {
    use super::*;
    use crate::keys::Key;
    use std::sync::mpsc;

    fn answered(keys: &[Key]) -> (Reviewed, Terminal<Vec<u8>>) {
        let (sender, receiver) = mpsc::channel();
        for key in keys {
            sender.send(key.clone()).unwrap();
        }
        let mut term = Terminal::mirror(Vec::new(), 60, 20, receiver);
        let choices = ["Yes, bypass", "Yes, manually"];
        let reviewed = term
            .review(
                &[(String::new(), "# Plan\n1. step".to_string())],
                &choices,
                "Tell what to change",
                &mut || false,
            )
            .unwrap();
        (reviewed, term)
    }

    #[test]
    fn a_choice_or_what_to_change_comes_back_and_the_panel_closes() {
        let (picked, term) = answered(&[Key::Down, Key::Enter]);
        assert_eq!(picked, Reviewed::Picked(1));
        assert!(term.dialog.is_none());
        let typed = [Key::Text("3".into()), Key::Text("less".into()), Key::Enter];
        assert_eq!(answered(&typed).0, Reviewed::Told("less".to_string()));
        assert_eq!(answered(&[Key::Escape]).0, Reviewed::Closed);
    }
}
