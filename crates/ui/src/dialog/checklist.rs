use super::draw::{DIALOG_ROWS, body_rows};
use super::{Answer, Dialog};
use crate::keys::Key;
use crate::theme::{self, Theme};

impl Dialog {
    pub fn checklist(title: &str, body: &[&str], items: &[&str], buttons: &[&str]) -> Dialog {
        let choices: Vec<&str> = items.iter().chain(buttons).copied().collect();
        let mut dialog = Dialog::new(title, body, &choices);
        dialog.marked = Some(vec![true; items.len()]);
        dialog.buttons = buttons.len();
        dialog
    }

    pub(super) fn checklist_key(&mut self, key: &Key) -> Option<Answer> {
        if self.buttons == 0 {
            return None;
        }
        let on_item = self.selected < self.items();
        match key {
            Key::Text(text) if text == " " && on_item => self.toggle(self.selected),
            Key::Enter if on_item => self.toggle(self.selected),
            Key::Enter if self.button_ready() => return Some(Some(Some(self.selected))),
            Key::Text(_) | Key::Paste(_) | Key::Backspace | Key::Enter => {}
            _ => return None,
        }
        Some(None)
    }

    pub(super) fn checklist_rows(&self, theme: &Theme, columns: usize) -> Vec<String> {
        let items = self.items();
        let shown = theme::window_around(items, self.selected.min(items), DIALOG_ROWS);
        let mut rows: Vec<String> = shown
            .flat_map(|row| self.row(theme, columns, row, row, None))
            .collect();
        rows.push(String::new());
        let buttons = items..self.choices.len();
        rows.extend(buttons.flat_map(|index| self.row(theme, columns, index, index, None)));
        rows
    }

    pub(super) fn checklist_at(&self, line: usize, columns: usize) -> Option<usize> {
        let room = columns.saturating_sub(5).max(1);
        let title = theme::wrap(&self.title, room).len();
        let body: usize = self.body.iter().map(|row| body_rows(row, room).len()).sum();
        let first = 1 + title + body + 1;
        let items = self.items();
        let shown: Vec<usize> =
            theme::window_around(items, self.selected.min(items), DIALOG_ROWS).collect();
        let below = line.checked_sub(first)?;
        if let Some(row) = shown.get(below) {
            return Some(*row);
        }
        let button = below.checked_sub(shown.len() + 1)?;
        (button < self.buttons).then_some(items + button)
    }

    pub(super) fn is_button(&self, index: usize) -> bool {
        self.buttons > 0 && index >= self.items()
    }

    pub fn marked_count(&self) -> usize {
        let marked = self.marked.as_deref().unwrap_or_default();
        marked.iter().filter(|on| **on).count()
    }

    fn items(&self) -> usize {
        self.choices.len().saturating_sub(self.buttons)
    }

    fn button_ready(&self) -> bool {
        self.selected > self.items() || self.marked_count() > 0
    }
}

#[cfg(test)]
mod tests;
