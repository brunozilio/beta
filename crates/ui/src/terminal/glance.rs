use super::{Event, Terminal};
use crate::dialog::{Dialog, Tab};
use crate::keys::Key;
use std::io::Write;

impl<W: Write> Terminal<W> {
    pub fn glance(&mut self, tabs: Vec<Tab>, opened: usize) -> Result<bool, String> {
        if !self.interactive || tabs.is_empty() || self.dialog.is_some() {
            return Ok(false);
        }
        self.dialog = Some(Dialog::panel(tabs).opened_at(opened));
        self.refresh()?;
        Ok(true)
    }

    pub(super) fn glanced(&mut self, key: &Key) -> Option<Option<Event>> {
        if !self.dialog.as_ref().is_some_and(|dialog| dialog.panel) {
            return None;
        }
        match key {
            Key::Background { .. } | Key::Resize { .. } => {
                self.special_key(key);
            }
            Key::Press(..) | Key::Drag(..) | Key::Release(..) => {
                self.selected(key);
            }
            _ => {
                let answered = self.dialog.as_mut().and_then(|dialog| dialog.answer(key));
                if answered.is_some() {
                    self.drop_dialog();
                }
            }
        }
        Some(None)
    }
}

#[cfg(test)]
mod tests;
