use super::{Input, Terminal};
use crate::dialog::{Dialog, Tab};
use crate::keys::Key;
use crate::slider::Slider;
use std::io::Write;

impl<W: Write> Terminal<W> {
    pub fn choose(
        &mut self,
        title: &str,
        body: &[&str],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        if !self.interactive || choices.is_empty() {
            return Ok(None);
        }
        self.start()?;
        self.end_stream()?;
        self.show_dialog(Dialog::new(title, body, choices))
    }

    pub fn ask(
        &mut self,
        title: &str,
        choices: &[&str],
        hints: &[&str],
        multi: bool,
    ) -> Result<Option<Vec<String>>, String> {
        if !self.interactive || choices.is_empty() {
            return Ok(None);
        }
        self.typed(Dialog::new(title, &[], choices).open_ended(hints, multi))
    }

    pub fn secret(&mut self, title: &str) -> Result<Option<String>, String> {
        if !self.interactive {
            return Ok(None);
        }
        let typed = self.typed(Dialog::secret(title))?;
        Ok(typed.and_then(|mut answers| answers.pop()))
    }

    pub fn text(&mut self, title: &str) -> Result<Option<String>, String> {
        if !self.interactive {
            return Ok(None);
        }
        let typed = self.typed(Dialog::new(title, &[], &[]).open_ended(&[], false))?;
        Ok(typed.and_then(|mut answers| answers.pop()))
    }

    pub(super) fn typed(&mut self, dialog: Dialog) -> Result<Option<Vec<String>>, String> {
        self.start()?;
        self.end_stream()?;
        self.dialog = Some(dialog);
        self.refresh()?;
        let answer = self.dialog_answer();
        let picked = self.dialog.take().map(|dialog| dialog.picked());
        self.refresh()?;
        Ok(answer?.and(picked))
    }

    pub fn pick(
        &mut self,
        title: &str,
        choices: &[&str],
        previews: Vec<Vec<String>>,
    ) -> Result<Option<usize>, String> {
        if !self.interactive || choices.is_empty() {
            return Ok(None);
        }
        self.start()?;
        self.end_stream()?;
        self.show_dialog(Dialog::new(title, &[], choices).searchable(previews))
    }

    pub fn panel(&mut self, tabs: Vec<Tab>) -> Result<bool, String> {
        if !self.interactive || tabs.is_empty() {
            return Ok(false);
        }
        self.start()?;
        self.end_stream()?;
        self.show_dialog(Dialog::panel(tabs))?;
        Ok(true)
    }

    pub(super) fn show_dialog(&mut self, dialog: Dialog) -> Result<Option<usize>, String> {
        self.dialog = Some(dialog);
        self.refresh()?;
        let answer = self.dialog_answer();
        self.dialog = None;
        self.refresh()?;
        answer
    }

    pub fn slide(&mut self, slider: Slider) -> Result<Option<usize>, String> {
        if !self.interactive || slider.levels.is_empty() {
            return Ok(None);
        }
        self.start()?;
        self.end_stream()?;
        self.show_dialog(Dialog::slider(slider))
    }

    pub fn confirm(&mut self, title: &str, body: &[&str]) -> Result<bool, String> {
        Ok(self.choose(title, body, &["Yes", "No"])? == Some(0))
    }

    pub(super) fn dialog_key(&mut self) -> Result<Key, String> {
        loop {
            match self.receive(self.pace()) {
                Input::Key(key) => return Ok(key),
                Input::Closed => return Ok(Key::Eof),
                Input::Idle => {}
            }
            self.refresh()?;
        }
    }

    pub(super) fn dialog_answer(&mut self) -> Result<Option<usize>, String> {
        loop {
            let key = self.dialog_key()?;
            if let Key::Background { .. } = key {
                self.special_key(&key);
                self.refresh()?;
                continue;
            }
            if let Key::Press(..) | Key::Drag(..) | Key::Release(..) = key {
                self.selected(&key);
                self.refresh()?;
                continue;
            }
            let Some(dialog) = self.dialog.as_mut() else {
                return Ok(None);
            };
            if let Some(answer) = dialog.answer(&key) {
                return Ok(answer);
            }
            self.refresh()?;
        }
    }
}
