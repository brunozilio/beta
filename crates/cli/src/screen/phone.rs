use super::Screen;
use remote::Input;
use std::io::Write;

impl<W: Write> Screen<W> {
    pub(super) fn phone_choice(
        &self,
        title: &str,
        lines: &[String],
        choices: &[&str],
    ) -> Option<Option<usize>> {
        if choices.is_empty() {
            return None;
        }
        let id = self.remote.panel(title, lines, choices, Input::Choice)?;
        Some(self.remote.wait_choice(id, choices))
    }

    pub(super) fn phone_text(&self, title: &str) -> Option<Option<String>> {
        let id = self.remote.panel(title, &[], &[], Input::Text)?;
        Some(self.remote.wait_text(id))
    }

    pub(super) fn phone_note(&self, title: &str, text: &str) -> bool {
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        self.remote.commanding() && {
            self.remote.panel(title, &lines, &[], Input::Choice);
            true
        }
    }
}
