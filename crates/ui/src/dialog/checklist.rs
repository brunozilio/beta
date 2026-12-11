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
mod tests {
    use super::*;
    use crate::theme::Level;

    fn repositories() -> Dialog {
        Dialog::checklist(
            "Which repositories?",
            &["3 match big-*"],
            &["big-a", "big-b", "big-c"],
            &["Clone", "Cancel"],
        )
    }

    fn drawn(dialog: &Dialog) -> String {
        dialog.lines(&Theme::new(Level::Plain), 80).join("\n")
    }

    #[test]
    fn every_item_starts_marked_and_the_buttons_sit_below_unmarked() {
        let dialog = repositories();
        let text = drawn(&dialog);
        assert!(text.contains("1. [x] big-a"), "{text}");
        assert!(text.contains("3. [x] big-c"), "{text}");
        assert!(
            text.contains("Clone") && !text.contains("[x] Clone"),
            "{text}"
        );
        assert!(text.contains("space or enter to toggle"), "{text}");
        assert_eq!(dialog.picked(), ["big-a", "big-b", "big-c"]);
    }

    #[test]
    fn space_and_enter_toggle_items_and_enter_on_a_button_answers_it() {
        let mut dialog = repositories();
        assert_eq!(dialog.answer(&Key::Text(" ".into())), None);
        assert_eq!(dialog.answer(&Key::Down), None);
        assert_eq!(dialog.answer(&Key::Enter), None);
        assert_eq!(dialog.picked(), ["big-c"]);
        assert_eq!(dialog.answer(&Key::Down), None);
        assert_eq!(dialog.answer(&Key::Down), None);
        assert_eq!(dialog.answer(&Key::Enter), Some(Some(3)));
    }

    #[test]
    fn clone_waits_while_nothing_is_marked_but_cancel_and_escape_still_answer() {
        let mut dialog = repositories();
        for _ in 0..3 {
            dialog.answer(&Key::Enter);
            dialog.answer(&Key::Down);
        }
        assert!(dialog.picked().is_empty());
        assert_eq!(dialog.answer(&Key::Enter), None);
        assert_eq!(dialog.answer(&Key::Down), None);
        assert_eq!(dialog.answer(&Key::Enter), Some(Some(4)));
        assert_eq!(repositories().answer(&Key::Escape), Some(None));
    }

    #[test]
    fn typing_never_answers_and_a_tap_toggles_an_item_or_presses_a_button() {
        let mut dialog = repositories();
        assert_eq!(dialog.answer(&Key::Text("2".into())), None);
        assert_eq!(dialog.picked().len(), 3);
        let first = dialog.checklist_at(4, 80);
        assert_eq!(first, Some(0));
        assert_eq!(dialog.tap(0), None);
        assert_eq!(dialog.picked(), ["big-b", "big-c"]);
        let clone = dialog.checklist_at(8, 80);
        assert_eq!(clone, Some(3));
        assert_eq!(dialog.tap(3), Some(Some(3)));
    }

    #[test]
    fn the_buttons_stay_in_view_under_a_long_list() {
        let names: Vec<String> = (0..30).map(|at| format!("big-{at}")).collect();
        let items: Vec<&str> = names.iter().map(String::as_str).collect();
        let dialog = Dialog::checklist("Which?", &[], &items, &["Clone", "Cancel"]);
        let text = drawn(&dialog);
        assert!(
            text.contains("Cancel") && !text.contains("big-29"),
            "{text}"
        );
    }
}
