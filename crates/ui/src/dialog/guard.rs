use super::Dialog;
use std::time::Instant;

impl Dialog {
    pub fn guarded(mut self, armed: Instant) -> Dialog {
        self.armed = Some(armed);
        if let Some(form) = self.form.as_mut() {
            form.review.armed = Some(armed);
            for step in &mut form.dialogs {
                step.armed = Some(armed);
            }
        }
        self
    }

    pub fn held(&self, now: Instant) -> bool {
        self.armed.is_some_and(|armed| now < armed)
    }

    pub(super) fn lettered(&self) -> Vec<Option<char>> {
        match self.armed {
            Some(_) => vec![None; self.choices.len()],
            None => shortcuts(&self.choices),
        }
    }
}

pub(super) fn shortcuts(choices: &[String]) -> Vec<Option<char>> {
    let firsts: Vec<Option<char>> = choices
        .iter()
        .map(|choice| {
            choice
                .chars()
                .next()
                .map(|c| c.to_ascii_lowercase())
                .filter(char::is_ascii_alphabetic)
        })
        .collect();
    firsts
        .iter()
        .map(|first| {
            first.filter(|c| firsts.iter().filter(|other| **other == Some(*c)).count() == 1)
        })
        .collect()
}
