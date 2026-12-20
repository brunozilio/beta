use super::Terminal;
use crate::clipboard;
use crate::editor::History;
use crate::theme::Theme;
use std::io::Write;

#[derive(Default)]
pub(super) struct Titled {
    pub(super) named: String,
    pub(super) seated: bool,
    pub(super) telling: super::telling::Telling,
}

impl<W: Write> Terminal<W> {
    pub(super) fn reach_clipboard(&mut self) {
        self.copy = clipboard::system;
        self.osc52 = clipboard::terminal_copies();
        self.clipboard_image = clipboard::image;
    }

    pub fn seat(&mut self, theme: Theme, history: Option<History>) {
        self.titled.seated = true;
        self.theme = theme;
        self.reach_clipboard();
        if let Some(history) = history {
            self.set_history(history);
        }
    }
}

#[cfg(test)]
mod tests;
