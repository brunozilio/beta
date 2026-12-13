use super::draw::body_rows;
use super::{Answer, Dialog};
use crate::keys::Key;
use crate::theme::Theme;
use std::ops::Range;
use sys::tr;

const WHEEL: usize = 3;

pub(super) struct Scrolled {
    lines: Range<usize>,
    height: usize,
}

impl Dialog {
    pub fn scrolling(mut self, lines: Range<usize>, height: usize) -> Dialog {
        let end = lines.end.min(self.body.len());
        let lines = lines.start.min(end)..end;
        self.scrolled = Some(Scrolled {
            lines,
            height: height.max(1),
        });
        self
    }

    pub(super) fn scrolled_key(&mut self, key: &Key) -> Option<Answer> {
        self.scrolled.as_ref()?;
        let (reach, page) = self.reach.get();
        if reach == 0 {
            return None;
        }
        let top = self.scroll.min(reach);
        self.scroll = match key {
            Key::WheelUp(..) => top.saturating_sub(WHEEL),
            Key::WheelDown(..) => (top + WHEEL).min(reach),
            Key::PageUp => top.saturating_sub(page),
            Key::PageDown => (top + page).min(reach),
            Key::Home => 0,
            Key::End => reach,
            _ => return None,
        };
        Some(None)
    }

    pub(super) fn body_lines(&self, theme: &Theme, room: usize) -> Vec<String> {
        let wrapped = |lines: &[String]| -> Vec<String> {
            lines
                .iter()
                .flat_map(|line| body_rows(line, room))
                .collect()
        };
        let Some(scrolled) = &self.scrolled else {
            return wrapped(&self.body);
        };
        let Range { start, end } = scrolled.lines;
        let mut out = wrapped(&self.body[..start]);
        let region = wrapped(&self.body[start..end]);
        let height = scrolled.height;
        let reach = region.len().saturating_sub(height);
        self.reach.set((reach, height));
        let top = self.scroll.min(reach);
        out.extend(region.iter().skip(top).take(height).cloned());
        if region.len() > height {
            let last = (top + height).min(region.len());
            out.push(theme.dim(&tr!(
                "{}–{} of {} · wheel or page up/down to scroll",
                top + 1,
                last,
                region.len()
            )));
        }
        out.extend(wrapped(&self.body[end..]));
        out
    }
}

#[cfg(test)]
mod tests;
