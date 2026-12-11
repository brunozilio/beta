use super::{Input, Terminal};
use crate::dialog::{Dialog, Filled, Step, Tab};
use crate::keys::Key;
use crate::slider::Slider;
use std::io::Write;
use sys::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watched {
    Picked(usize),
    Closed,
    Changed,
}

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
        let mut dialog = Dialog::new(title, body, choices);
        self.closed.restore(&mut dialog);
        self.show_dialog(dialog)
    }

    pub fn watch(
        &mut self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Watched, String> {
        if !self.interactive || choices.is_empty() {
            return Ok(Watched::Closed);
        }
        self.start()?;
        self.end_stream()?;
        self.dialog = Some(Dialog::new(title, body, choices));
        self.refresh()?;
        let answer = self.dialog_answer(changed);
        self.close_dialog()?;
        answer
    }

    pub fn form(
        &mut self,
        steps: Vec<Step>,
        submit: &str,
        back: bool,
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Filled, String> {
        if !self.interactive || steps.is_empty() {
            return Ok(Filled::Left);
        }
        self.start()?;
        self.end_stream()?;
        self.dialog = Some(Dialog::form(steps, submit, back));
        self.refresh()?;
        let answer = self.dialog_answer(changed);
        let finished = matches!(answer, Ok(Watched::Picked(_)));
        let filled = self.dialog.as_ref().map(|dialog| dialog.filled(finished));
        self.close_dialog()?;
        answer?;
        Ok(filled.unwrap_or(Filled::Left))
    }

    pub fn secret(&mut self, title: &str) -> Result<Option<String>, String> {
        if !self.interactive {
            return Ok(None);
        }
        let typed = self.typed(Dialog::secret(title), &mut || false)?;
        Ok(typed.and_then(|mut answers| answers.pop()))
    }

    pub fn text(&mut self, title: &str) -> Result<Option<String>, String> {
        if !self.interactive {
            return Ok(None);
        }
        let typed = self.typed(
            Dialog::new(title, &[], &[]).open_ended(&[], false),
            &mut || false,
        )?;
        Ok(typed.and_then(|mut answers| answers.pop()))
    }

    pub(super) fn typed(
        &mut self,
        dialog: Dialog,
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Option<Vec<String>>, String> {
        self.start()?;
        self.end_stream()?;
        self.dialog = Some(dialog);
        self.refresh()?;
        let answer = self.dialog_answer(changed).map(Watched::picked);
        let picked = self.dialog.as_ref().map(Dialog::picked);
        self.close_dialog()?;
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
        let mut dialog = Dialog::new(title, &[], choices).searchable(previews);
        self.closed.restore(&mut dialog);
        self.show_dialog(dialog)
    }

    pub fn panel(&mut self, tabs: Vec<Tab>, opened: usize) -> Result<bool, String> {
        if !self.interactive || tabs.is_empty() {
            return Ok(false);
        }
        self.start()?;
        self.end_stream()?;
        self.show_dialog(Dialog::panel(tabs).opened_at(opened))?;
        Ok(true)
    }

    pub(super) fn show_dialog(&mut self, dialog: Dialog) -> Result<Option<usize>, String> {
        self.dialog = Some(dialog);
        self.refresh()?;
        let answer = self.dialog_answer(&mut || false);
        self.close_dialog()?;
        answer.map(Watched::picked)
    }

    fn close_dialog(&mut self) -> Result<(), String> {
        let closed = self.drop_dialog();
        if self.turn.is_some() {
            return self.refresh();
        }
        self.kept = closed;
        Ok(())
    }

    pub(super) fn drop_dialog(&mut self) -> Option<Dialog> {
        self.reveal = None;
        let closed = self.dialog.take();
        self.closed.remember(closed.as_ref());
        closed
    }

    pub fn loading(&mut self, title: &str, text: &str) -> Result<(), String> {
        if !self.interactive {
            return Ok(());
        }
        self.start()?;
        self.end_stream()?;
        self.dialog = Some(Dialog::loading(title, text));
        self.refresh()
    }

    pub fn animate(&mut self) -> Result<(), String> {
        self.refresh()
    }

    pub fn loaded(&mut self) -> Result<(), String> {
        self.close_dialog()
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
        Ok(self.choose(title, body, &[tr!("Yes"), tr!("No")])? == Some(0))
    }

    pub(super) fn dialog_key(
        &mut self,
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Option<Key>, String> {
        loop {
            match self.receive(self.pace()) {
                Input::Key(key) => return Ok(Some(key)),
                Input::Closed => return Ok(Some(Key::Eof)),
                Input::Idle if changed() => return Ok(None),
                Input::Idle => {}
            }
            self.refresh()?;
        }
    }

    pub(super) fn dialog_answer(
        &mut self,
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Watched, String> {
        loop {
            let Some(key) = self.dialog_key(changed)? else {
                return Ok(Watched::Changed);
            };
            if let Key::Background { .. } | Key::Resize { .. } = key {
                self.special_key(&key);
                self.refresh()?;
                continue;
            }
            if let Key::Press(..) | Key::Drag(..) | Key::Release(..) = key {
                if let Some(answer) = self.dialog_tapped(&key) {
                    return Ok(answer);
                }
                self.selected(&key);
                self.refresh()?;
                continue;
            }
            if self.wheel_above_dialog(&key) {
                self.scrolled(&key);
                self.refresh()?;
                continue;
            }
            let Some(dialog) = self.dialog.as_mut() else {
                return Ok(Watched::Closed);
            };
            if let Some(answer) = dialog.answer(&key) {
                return Ok(answer.map_or(Watched::Closed, Watched::Picked));
            }
            self.refresh()?;
        }
    }
}

impl<W: Write> Terminal<W> {
    fn wheel_above_dialog(&self, key: &Key) -> bool {
        let (Key::WheelUp(row, _) | Key::WheelDown(row, _)) = *key else {
            return false;
        };
        row < self.dialog_top()
    }

    fn dialog_top(&self) -> usize {
        let rows = self.screen.rows();
        let Some(dialog) = self.dialog.as_ref() else {
            return rows;
        };
        let lines = if dialog.panel {
            dialog.panel_lines(&self.theme, self.columns(), rows)
        } else {
            dialog.lines(&self.theme, self.columns())
        };
        rows.saturating_sub(self.revealed(lines).len())
    }

    fn dialog_tapped(&mut self, key: &Key) -> Option<Watched> {
        let row = self.tapped_row(key)?;
        let (columns, rows) = (self.columns(), self.screen.rows());
        let dialog = self.dialog.as_mut().filter(|dialog| !dialog.panel)?;
        let count = dialog.lines(&self.theme, columns).len();
        let shown = count.min(rows);
        let line = row.checked_sub(rows - shown)? + (count - shown);
        let choice = dialog.choice_at(line, columns)?;
        self.selection = None;
        let answer = dialog.tap(choice)?;
        Some(answer.map_or(Watched::Closed, Watched::Picked))
    }
}

impl Watched {
    fn picked(self) -> Option<usize> {
        match self {
            Watched::Picked(at) => Some(at),
            Watched::Closed | Watched::Changed => None,
        }
    }
}
