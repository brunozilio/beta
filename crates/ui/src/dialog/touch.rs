use super::draw::{DIALOG_ROWS, body_rows};
use super::{Answer, Dialog};
use crate::keys::Key;
use crate::theme;

impl Dialog {
    pub fn choice_at(&self, line: usize, columns: usize) -> Option<usize> {
        if let Some(form) = &self.form {
            let line = line.checked_sub(form.heading_rows())?;
            return form.current().choice_at(line, columns);
        }
        if self.buttons > 0 {
            return self.checklist_at(line, columns);
        }
        if self.panel || self.slider.is_some() || (self.field() && self.fills.is_empty()) {
            return None;
        }
        let room = columns.saturating_sub(5).max(1);
        let title = theme::wrap(&self.title, room).len();
        let search = usize::from(self.search.is_some());
        let body: usize = self.body.iter().map(|row| body_rows(row, room).len()).sum();
        let mut at = 1 + title + body + search + 1;
        if self.field() {
            let below = line.checked_sub(at + 1)?;
            return (below < self.fills.len()).then_some(below + 1);
        }
        let visible = self.visible();
        for row in theme::window_around(visible.len(), self.selected, DIALOG_ROWS) {
            let hint = self
                .hints
                .get(visible[row])
                .is_some_and(|hint| !hint.is_empty());
            let tall = 1 + usize::from(hint);
            if (at..at + tall).contains(&line) {
                return Some(row);
            }
            at += tall;
        }
        None
    }

    pub fn tap(&mut self, row: usize) -> Answer {
        if let Some(form) = self.form.as_mut() {
            return form.tap(row);
        }
        if self.field() && row > 0 {
            self.fill(row - 1);
            return Some(Some(0));
        }
        self.selected = row;
        if self.buttons > 0 {
            return self.answer(&Key::Enter);
        }
        if self.on_other() {
            return None;
        }
        if self.marked.is_some() {
            self.toggle(row);
            return None;
        }
        self.answer(&Key::Enter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Level, Theme};

    fn line_of(dialog: &Dialog, text: &str) -> usize {
        let lines = dialog.lines(&Theme::new(Level::Plain), 40);
        lines.iter().position(|line| line.contains(text)).unwrap()
    }

    #[test]
    fn a_tap_on_a_choice_picks_it_and_a_tap_elsewhere_finds_none() {
        let mut dialog = Dialog::new("Allow this tool call?", &["bash", "  ls"], &["Yes", "No"]);
        let no = line_of(&dialog, "No");
        assert_eq!(dialog.choice_at(no, 40), Some(1));
        assert_eq!(dialog.choice_at(line_of(&dialog, "bash"), 40), None);
        assert_eq!(dialog.tap(1), Some(Some(1)));
    }

    #[test]
    fn a_hint_line_belongs_to_its_choice_and_other_waits_for_typing() {
        let mut dialog =
            Dialog::new("Pick", &[], &["Red", "Blue"]).open_ended(&["warm", "cold"], false);
        let cold = line_of(&dialog, "cold");
        assert_eq!(dialog.choice_at(cold, 40), Some(1));
        let other = line_of(&dialog, "Other");
        assert_eq!(dialog.choice_at(other, 40), Some(2));
        assert_eq!(dialog.tap(2), None);
        assert!(dialog.on_other());
    }

    #[test]
    fn a_tap_toggles_a_choice_of_many_and_a_swipe_moves_the_selection() {
        let mut dialog = Dialog::new("Pick", &[], &["Red", "Blue"]).open_ended(&[], true);
        assert_eq!(dialog.tap(1), None);
        dialog.answer(&Key::Enter);
        assert_eq!(dialog.picked(), vec!["Blue".to_string()]);
        let mut list = Dialog::new("Pick", &[], &["Red", "Blue", "Green"]);
        list.answer(&Key::WheelDown(0, 0));
        list.answer(&Key::WheelDown(0, 0));
        assert_eq!(list.selected, 2);
        list.answer(&Key::WheelUp(0, 0));
        assert_eq!(list.selected, 1);
    }
}
