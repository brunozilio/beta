use super::Dialog;
use crate::theme::{self, Theme, Tone};
use std::time::Instant;

const DOT_MS: u128 = 400;
const DOTS: usize = 3;

impl Dialog {
    pub fn loading(title: &str, text: &str) -> Dialog {
        let mut dialog = Dialog::new(title, &[text], &[]);
        dialog.since = Some(Instant::now());
        dialog
    }

    pub(super) fn loading_lines(
        &self,
        theme: &Theme,
        columns: usize,
        since: Instant,
    ) -> Vec<String> {
        let room = columns.saturating_sub(5).max(1);
        let shown = 1 + (since.elapsed().as_millis() / DOT_MS) as usize % DOTS;
        let dots = format!("{}{}", ".".repeat(shown), " ".repeat(DOTS - shown));
        let text = self.body.first().map_or("", String::as_str);
        let mut inner: Vec<String> = theme::wrap(&self.title, room)
            .iter()
            .map(|row| theme.bold(row))
            .collect();
        inner.push(String::new());
        inner.push(theme.dim(&format!("{text}{dots}")));
        let mut lines = theme::frame(theme, &inner, columns.saturating_sub(1), Tone::Accent);
        lines.push(String::new());
        lines
    }
}

#[cfg(test)]
mod tests;
