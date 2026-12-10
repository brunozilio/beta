use super::draw::{FIELD_FOOTER, MULTI_FOOTER, TYPE_FOOTER};
use super::form::Form;
use crate::theme::{self, Theme};

const FORM_PICK: &str = "enter to select · ←→ or tab to switch · esc to cancel";
const FORM_TYPE: &str = "type your answer · enter to continue · tab to switch · esc to cancel";
const FORM_MULTI: &str = "space to toggle · enter to continue · ←→ to switch · esc to cancel";
const ARROWS: usize = 6;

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
        let (start, end) = window(&names, at, room.saturating_sub(ARROWS));
        let shown: Vec<String> = (start..end)
            .map(|place| match place == at {
                true => theme.inverse(&theme.bold(&format!(" {} ", names[place]))),
                false => format!(" {} ", names[place]),
            })
            .collect();
        let before = if start > 0 { "…" } else { " " };
        let after = if end < names.len() { "…" } else { " " };
        let line = format!(
            "{}{before}{}{after}{}",
            theme.dim("←"),
            shown.join(" "),
            theme.dim("→")
        );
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
        let footer = self.current().footer();
        if self.single() {
            return footer;
        }
        match footer {
            FIELD_FOOTER | TYPE_FOOTER => FORM_TYPE,
            MULTI_FOOTER => FORM_MULTI,
            _ => FORM_PICK,
        }
    }
}

fn window(names: &[String], at: usize, room: usize) -> (usize, usize) {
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
