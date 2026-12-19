use super::{Input, REVEAL, Terminal};
use crate::dialog::{Dialog, Filled, Step};
use crate::keys::Key;
use std::io::Write;
use std::ops::Range;
use std::time::{Duration, Instant};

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

    pub fn propose(
        &mut self,
        title: &str,
        body: &[&str],
        (choices, grace): (&[&str], Duration),
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Watched, String> {
        let dialog = Dialog::new(title, body, choices).guarded(self.armed(grace));
        self.drain();
        self.watching(dialog, changed)
    }

    pub fn approve(
        &mut self,
        title: &str,
        body: &[&str],
        (lines, height): (Range<usize>, usize),
        (choices, grace): (&[&str], Duration),
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Watched, String> {
        let dialog = Dialog::new(title, body, choices)
            .scrolling(lines, height)
            .guarded(self.armed(grace));
        self.drain();
        self.watching(dialog, changed)
    }

    pub fn question(
        &mut self,
        steps: Vec<Step>,
        submit: &str,
        grace: Duration,
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Filled, String> {
        if !self.interactive || steps.is_empty() {
            return Ok(Filled::Left);
        }
        let dialog = Dialog::form(steps, submit, false).guarded(self.armed(grace));
        self.drain();
        self.filling(dialog, changed)
    }

    pub(super) fn armed(&self, grace: Duration) -> Instant {
        let shown = if self.motion { REVEAL } else { Duration::ZERO };
        Instant::now() + shown + grace
    }

    pub(super) fn drain(&mut self) {
        while let Input::Key(key) = self.receive(Duration::ZERO) {
            if let Key::Background { .. } | Key::Resize { .. } = key {
                self.special_key(&key);
            } else {
                self.typed_ahead(&key);
            }
        }
    }

    pub(super) fn typed_ahead(&mut self, key: &Key) {
        match key {
            Key::Text(_) | Key::Backspace => self.edit_line(key.clone()),
            Key::Paste(text) => self.paste(text),
            _ => {}
        }
    }

    pub(super) fn held(&self, key: &Key) -> bool {
        let closing = matches!(key, Key::Escape | Key::Interrupt | Key::Eof);
        let dialog = self.dialog.as_ref();
        !closing && dialog.is_some_and(|dialog| dialog.held(Instant::now()))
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
