use super::draw::body_rows;
use super::tabs::window;
use super::{Answer, CARET, Dialog};
use crate::keys::Key;
use crate::markdown::Markdown;
use crate::theme::{self, Theme};
use sys::tr;

const WHEEL: usize = 3;
const INDENT: &str = "  ";

impl Dialog {
    pub fn review(
        theme: &Theme,
        pages: &[(String, String)],
        choices: &[&str],
        tell: &str,
    ) -> Dialog {
        let mut dialog = Dialog::new(tr!("Ready to go ahead?"), &[], choices).telling(tell);
        dialog.tabs = pages
            .iter()
            .map(|(name, text)| (name.clone(), rendered(theme, text)))
            .collect();
        dialog.body = dialog
            .tabs
            .first()
            .map(|(_, body)| body.clone())
            .unwrap_or_default();
        dialog.plan = true;
        dialog
    }

    pub(super) fn review_key(&mut self, key: &Key) -> Option<Answer> {
        let paged = self.tabs.len() > 1;
        match key {
            Key::Tab if paged => return Some(self.page(1)),
            Key::BackTab if paged => return Some(self.page(-1)),
            Key::Right if paged && !self.on_other() => return Some(self.page(1)),
            Key::Left if paged && !self.on_other() => return Some(self.page(-1)),
            _ => {}
        }
        let (reach, page) = self.reach.get();
        let top = self.scroll.min(reach);
        self.scroll = match key {
            Key::WheelUp(..) => top.saturating_sub(WHEEL),
            Key::WheelDown(..) => (top + WHEEL).min(reach),
            Key::PageUp => top.saturating_sub(page.max(1)),
            Key::PageDown => (top + page.max(1)).min(reach),
            Key::Home if !self.on_other() => 0,
            Key::End if !self.on_other() => reach,
            _ => return None,
        };
        Some(None)
    }

    fn page(&mut self, step: isize) -> Answer {
        let last = self.tabs.len().saturating_sub(1) as isize;
        let at = (self.tab as isize + step).clamp(0, last) as usize;
        if at != self.tab {
            self.tab = at;
            self.body = self.tabs[at].1.clone();
            self.scroll = 0;
        }
        None
    }

    fn pages_row(&self, theme: &Theme, room: usize) -> Vec<String> {
        if self.tabs.len() < 2 {
            return Vec::new();
        }
        let names: Vec<String> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(at, (name, _))| format!("{} {name}", at + 1))
            .collect();
        let (start, end) = window(&names, self.tab, room.saturating_sub(2));
        let shown: Vec<String> = (start..end)
            .map(|at| match at == self.tab {
                true => theme.inverse(&theme.bold(&format!(" {} ", names[at]))),
                false => format!(" {} ", names[at]),
            })
            .collect();
        let before = if start > 0 { "…" } else { "" };
        let after = if end < names.len() { "…" } else { "" };
        vec![
            format!("{INDENT}{before}{}{after}", shown.join(" ")),
            String::new(),
        ]
    }

    pub fn review_lines(&self, theme: &Theme, columns: usize, rows: usize) -> Vec<String> {
        let width = columns.saturating_sub(1);
        let room = columns.saturating_sub(INDENT.len() + 1).max(1);
        let mut head = vec![theme.accent(&"─".repeat(width))];
        head.extend(
            theme::wrap(&self.title, room)
                .iter()
                .map(|row| format!("{INDENT}{}", theme.accent(&theme.bold(row)))),
        );
        head.push(String::new());
        head.extend(self.pages_row(theme, room));
        head.push(theme.dim(&"╌".repeat(width)));
        let plan: Vec<String> = self
            .body
            .iter()
            .flat_map(|line| body_rows(line, room))
            .collect();
        let mut tail = vec![String::new()];
        tail.push(format!(
            "{INDENT}{}",
            theme.bold(tr!("Would you like to proceed?"))
        ));
        tail.push(String::new());
        let choices = self.rows(theme, columns.saturating_sub(INDENT.len()));
        tail.extend(choices.iter().map(|row| format!("{INDENT}{row}")));
        tail.push(String::new());
        let height = rows.saturating_sub(head.len() + tail.len() + 1).max(1);
        let reach = plan.len().saturating_sub(height);
        self.reach.set((reach, height));
        let top = self.scroll.min(reach);
        let shown = plan.iter().skip(top).take(height);
        let mut lines = head;
        lines.extend(shown.map(|row| format!("{INDENT}{row}")));
        tail[0] = self.rule(theme, width, (top, height, plan.len()));
        lines.extend(tail);
        let footer = match self.tabs.len() > 1 {
            true => tr!("tab or ←→ to switch files · enter to choose · esc to cancel"),
            false => self.footer(),
        };
        lines.push(theme.dim(&format!(
            "{INDENT}{}",
            theme::clip(footer, columns.saturating_sub(4))
        )));
        self.caret_at(&mut lines);
        lines
    }

    fn rule(
        &self,
        theme: &Theme,
        width: usize,
        (top, height, total): (usize, usize, usize),
    ) -> String {
        if total <= height {
            return theme.accent(&"─".repeat(width));
        }
        let last = (top + height).min(total);
        let place = tr!(
            "{}–{} of {} · wheel or page up/down to scroll",
            top + 1,
            last,
            total
        );
        let place = theme::clip(&place, width.saturating_sub(6));
        let left = width.saturating_sub(theme::width(&place) + 4);
        format!(
            "{} {} {}",
            theme.accent(&"─".repeat(left)),
            theme.dim(&place),
            theme.accent("──")
        )
    }

    fn caret_at(&self, lines: &mut [String]) {
        self.spot.set(None);
        for (row, line) in lines.iter_mut().enumerate() {
            let Some(at) = line.find(CARET) else {
                continue;
            };
            let column = theme::width(&line[..at]);
            line.remove(at);
            self.spot.set(Some((row, column)));
            return;
        }
    }
}

fn rendered(theme: &Theme, text: &str) -> Vec<String> {
    let mut markdown = Markdown::new();
    text.lines()
        .filter_map(|line| markdown.line(theme, line))
        .collect()
}

#[cfg(test)]
mod tests;
