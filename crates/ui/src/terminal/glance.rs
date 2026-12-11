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
mod tests {
    use super::super::{Event, Terminal, Turn};
    use crate::dialog::Tab;
    use crate::keys::Key;
    use crate::screen::Screen;
    use crate::theme::{Level, Theme};
    use std::time::Instant;

    fn working() -> Terminal<Vec<u8>> {
        let mut term = Terminal::new(Vec::new(), Vec::new(), true);
        term.screen = Screen::new(60, 16);
        term.theme = Theme::new(Level::Plain);
        term.turn = Some(Turn {
            started: Instant::now(),
            label: "Thinking".to_string(),
            tokens: 0,
            verb: "Working",
        });
        term
    }

    fn tabs() -> Vec<Tab> {
        vec![
            ("Status".to_string(), vec!["model  alpha".to_string()]),
            ("Usage".to_string(), vec!["12% used".to_string()]),
        ]
    }

    #[test]
    fn a_panel_opened_during_a_turn_takes_the_keys_and_esc_closes_it_without_interrupting() {
        let mut term = working();
        assert_eq!(term.glance(tabs(), 1), Ok(true));
        assert!(term.frame().iter().any(|row| row.contains("12% used")));
        assert_eq!(term.on_key(Key::Text("x".to_string())), None);
        assert_eq!(term.line.text, "");
        assert_eq!(term.on_key(Key::Escape), None);
        assert!(term.dialog.is_none());
        assert!(term.turn.is_some());
        assert_eq!(term.on_key(Key::Escape), Some(Event::Interrupt));
    }

    #[test]
    fn a_panel_opened_during_a_turn_never_covers_another_dialog() {
        let mut term = working();
        assert_eq!(term.glance(tabs(), 0), Ok(true));
        assert_eq!(term.glance(tabs(), 1), Ok(false));
        assert!(term.frame().iter().any(|row| row.contains("alpha")));
    }
}
