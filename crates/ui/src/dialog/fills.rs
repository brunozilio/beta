use super::{Answer, Dialog};
use crate::keys::Key;
use crate::theme::{self, POINTER, Theme};

impl Dialog {
    pub fn with_fills(mut self, fills: &[(String, String)]) -> Dialog {
        self.fills = fills.to_vec();
        self
    }

    pub(super) fn fill_key(&mut self, key: &Key) -> Option<Answer> {
        let last = self.fills.len().checked_sub(1)?;
        self.filling = match (key, self.filling) {
            (Key::Down | Key::WheelDown(..), None) => Some(0),
            (Key::Down | Key::WheelDown(..), Some(at)) => Some((at + 1).min(last)),
            (Key::Up | Key::WheelUp(..), Some(at)) => at.checked_sub(1),
            (Key::Enter, Some(at)) => {
                self.fill(at);
                return Some(Some(Some(0)));
            }
            (Key::Text(_) | Key::Paste(_) | Key::Backspace | Key::Delete, Some(_)) => {
                self.filling = None;
                return None;
            }
            _ => return None,
        };
        Some(None)
    }

    pub(super) fn fill(&mut self, at: usize) {
        if let Some((_, value)) = self.fills.get(at) {
            self.typed = Some(value.clone());
            self.caret = value.chars().count();
        }
        self.filling = None;
    }

    pub(super) fn fill_rows(&self, theme: &Theme, columns: usize) -> Vec<String> {
        let room = columns.saturating_sub(9);
        let widest = self.fills.iter().map(|(label, _)| theme::width(label));
        let widest = widest.max().unwrap_or(0);
        let row = |(at, (label, value)): (usize, &(String, String))| {
            let gap = " ".repeat(widest - theme::width(label) + 2);
            let text = theme::fit(&format!("{label}{gap}{value}"), room);
            match self.filling == Some(at) {
                true => theme.accent(&format!("{POINTER} {text}")),
                false => format!("  {}", theme.dim(&text)),
            }
        };
        self.fills.iter().enumerate().map(row).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Dialog, Field, Step};
    use crate::keys::Key;
    use crate::theme::{Level, POINTER, Theme};

    fn fills() -> Vec<(String, String)> {
        [
            ("OpenRouter", "https://openrouter.ai/api/v1"),
            ("Ollama", "http://localhost:11434/v1"),
        ]
        .iter()
        .map(|(label, value)| (label.to_string(), value.to_string()))
        .collect()
    }

    fn connect_steps() -> Vec<Step> {
        vec![
            Step {
                header: "Address".to_string(),
                title: "Address?".to_string(),
                choices: fills(),
                field: Field::Text,
                needs: None,
            },
            Step {
                header: "Key".to_string(),
                title: "Key?".to_string(),
                choices: Vec::new(),
                field: Field::Secret,
                needs: None,
            },
        ]
    }

    fn address() -> Dialog {
        Dialog::new("Address", &[], &[])
            .open_ended(&[], false)
            .with_fills(&fills())
    }

    fn drawn(dialog: &Dialog) -> Vec<String> {
        dialog.lines(&Theme::new(Level::Plain), 60)
    }

    #[test]
    fn the_field_starts_empty_with_the_suggestions_listed_below_it() {
        let dialog = address();
        assert!(dialog.picked().is_empty());
        let lines = drawn(&dialog);
        let at = |text: &str| lines.iter().position(|line| line.contains(text));
        let (field, openrouter, ollama) = (at(POINTER), at("OpenRouter"), at("Ollama"));
        assert!(
            field.is_some() && field < openrouter && openrouter < ollama,
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line.contains("http://localhost:11434/v1"))
        );
    }

    #[test]
    fn while_a_suggestion_is_chosen_the_field_shows_no_pointer_and_no_shortcut() {
        let mut dialog = address();
        dialog.answer(&Key::Down);
        let lines = drawn(&dialog);
        let pointed: Vec<&String> = lines.iter().filter(|line| line.contains(POINTER)).collect();
        assert_eq!(pointed.len(), 1, "{lines:?}");
        assert!(pointed[0].contains("OpenRouter"));
        assert!(!lines.iter().any(|line| line.contains("(o)")), "{lines:?}");
    }

    #[test]
    fn enter_on_a_suggestion_picks_it_and_the_field_stays_editable_afterwards() {
        let mut dialog = address();
        assert_eq!(dialog.answer(&Key::Down), None);
        assert_eq!(dialog.answer(&Key::Down), None);
        assert_eq!(dialog.answer(&Key::Enter), Some(Some(0)));
        assert_eq!(dialog.picked(), ["http://localhost:11434/v1"]);
        dialog.answer(&Key::Backspace);
        dialog.answer(&Key::Text("2".to_string()));
        assert_eq!(dialog.picked(), ["http://localhost:11434/v2"]);
    }

    #[test]
    fn up_from_the_first_suggestion_returns_to_the_field_and_typing_goes_there() {
        let mut dialog = address();
        dialog.answer(&Key::Down);
        dialog.answer(&Key::Up);
        assert_eq!(dialog.answer(&Key::Enter), None);
        assert!(dialog.picked().is_empty());
        dialog.answer(&Key::Down);
        dialog.answer(&Key::Text("h".to_string()));
        assert_eq!(dialog.picked(), ["h"]);
    }

    #[test]
    fn a_tap_on_a_suggestion_fills_the_field() {
        let mut dialog = address();
        let lines = drawn(&dialog);
        let ollama = lines.iter().position(|line| line.contains("Ollama"));
        let row = ollama.and_then(|line| dialog.choice_at(line, 60));
        assert_eq!(row, Some(2));
        assert_eq!(dialog.tap(2), Some(Some(0)));
        assert_eq!(dialog.picked(), ["http://localhost:11434/v1"]);
    }

    #[test]
    fn a_tap_on_a_suggestion_in_a_form_moves_on_to_the_next_step() {
        let mut form = Dialog::form(connect_steps(), "Connect", false);
        let lines = drawn(&form);
        let ollama = lines.iter().position(|line| line.contains("Ollama"));
        let row = ollama.and_then(|line| form.choice_at(line, 60));
        assert_eq!(row.map(|row| form.tap(row)), Some(None));
        let lines = drawn(&form).join("\n");
        assert!(
            lines.contains("Key?") && !lines.contains("Ollama"),
            "{lines}"
        );
    }

    #[test]
    fn a_text_step_of_a_form_offers_its_choices_as_suggestions() {
        let mut form = Dialog::form(connect_steps(), "Connect", false);
        form.answer(&Key::Down);
        form.answer(&Key::Enter);
        form.answer(&Key::Text("sk-1".to_string()));
        form.answer(&Key::Enter);
        let filled = form.filled(true);
        let expected = vec![
            vec!["https://openrouter.ai/api/v1".to_string()],
            vec!["sk-1".to_string()],
        ];
        assert_eq!(filled, super::super::Filled::Done(expected));
    }
}
