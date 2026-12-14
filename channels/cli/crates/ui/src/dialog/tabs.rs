use super::form::Form;
use super::typing::Typing;
use crate::theme::{self, Theme};
use words::tr;

const ELLIPSES: usize = 2;

impl Form {
    pub(super) fn heading(&self, theme: &Theme, room: usize) -> Vec<String> {
        if self.single() {
            return Vec::new();
        }
        let order = self.order();
        let names: Vec<String> = order.iter().map(|&index| self.name(index)).collect();
        let at = order
            .iter()
            .position(|&index| index == self.at)
            .unwrap_or(0);
        let (start, end) = window(&names, at, room.saturating_sub(ELLIPSES));
        let shown: Vec<String> = (start..end)
            .map(|place| match place == at {
                true => theme.inverse(&theme.bold(&format!(" {} ", names[place]))),
                false => format!(" {} ", names[place]),
            })
            .collect();
        let before = if start > 0 { "…" } else { "" };
        let after = if end < names.len() { "…" } else { "" };
        let line = format!("{before}{}{after}", shown.join(" "));
        vec![line, String::new()]
    }

    pub(super) fn heading_rows(&self) -> usize {
        match self.single() {
            true => 0,
            false => 2,
        }
    }

    fn name(&self, index: usize) -> String {
        match self.steps.get(index) {
            Some(step) if self.done(index) => format!("☒ {}", step.header),
            Some(step) => format!("☐ {}", step.header),
            None => format!(
                "✔ {}",
                self.review.choices.first().map_or("", String::as_str)
            ),
        }
    }

    pub(super) fn footer(&self) -> &'static str {
        let current = self.current();
        if self.single() {
            return current.footer();
        }
        match current.typing() {
            Typing::Fill => tr!("enter to fill · ↑↓ · tab to switch · esc to cancel"),
            Typing::Suggested => tr!(
                "type your answer · ↓ for suggestions · enter to continue · tab to switch · esc to cancel"
            ),
            Typing::Field | Typing::Type => {
                tr!("type your answer · enter to continue · tab to switch · esc to cancel")
            }
            Typing::Multi | Typing::Checklist => {
                tr!("space to toggle · enter to continue · ←→ to switch · esc to cancel")
            }
            Typing::Pick | Typing::Search => {
                tr!("enter to select · ←→ or tab to switch · esc to cancel")
            }
        }
    }
}

pub(super) fn window(names: &[String], at: usize, room: usize) -> (usize, usize) {
    let wide = |start: usize, end: usize| {
        names[start..end]
            .iter()
            .map(|name| theme::width(name) + 3)
            .sum::<usize>()
    };
    let (mut start, mut end) = (0, names.len());
    while end - start > 1 && wide(start, end) > room {
        if end - 1 > at {
            end -= 1;
        } else {
            start += 1;
        }
    }
    (start, end)
}
