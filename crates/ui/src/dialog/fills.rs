use super::{Answer, Dialog};
use crate::keys::Key;
use crate::safe;
use crate::theme::{self, POINTER, Theme};

impl Dialog {
    pub fn with_fills(mut self, fills: &[(String, String)]) -> Dialog {
        let safe = |(label, value): &(String, String)| (safe::styled(label), safe::text(value));
        self.fills = fills.iter().map(safe).collect();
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
mod tests;
