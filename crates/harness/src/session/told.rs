use super::{Parts, Session};
use runtime::held;
use std::sync::Mutex;
use std::sync::atomic::Ordering;

const DEFAULT_MODE: usize = 0;

#[derive(Debug)]
pub(crate) struct Told {
    mode: Mutex<Option<usize>>,
    advisor: bool,
    pub(super) widened: Vec<String>,
}

impl Told {
    pub(super) fn fresh() -> Self {
        Told {
            mode: Mutex::new(Some(DEFAULT_MODE)),
            advisor: false,
            widened: Vec::new(),
        }
    }

    pub(super) fn unknown() -> Self {
        Told {
            mode: Mutex::new(None),
            advisor: false,
            widened: Vec::new(),
        }
    }

    pub(crate) fn mode_change(&self, parts: &Parts, at: usize) -> Option<String> {
        let at = at % parts.modes.len().max(1);
        let mut told = held(&self.mode);
        if *told == Some(at) {
            return None;
        }
        *told = Some(at);
        let mode = parts.mode_at(at);
        let note = format!("{} {}.", parts.prompts.mode, mode.name());
        if mode.instructions().is_empty() {
            return Some(note);
        }
        Some(format!("{note}\n\n{}", mode.instructions()))
    }
}

impl Session<'_> {
    pub(super) fn settled(&mut self) -> Vec<String> {
        let at = self.mode.load(Ordering::SeqCst);
        let mut notes: Vec<String> = self.told.mode_change(&self.parts, at).into_iter().collect();
        let advisor = self.saved.advisor;
        if self.told.advisor != advisor {
            let texts = &self.parts.prompts;
            let note = if advisor {
                texts.advisor_guidance
            } else {
                texts.advisor_off
            };
            notes.push(note.to_string());
            self.told.advisor = advisor;
        }
        let widened = std::mem::take(&mut self.told.widened);
        let prompts = &self.parts.prompts;
        notes.extend(
            widened
                .iter()
                .map(|folder| format!("{} {folder}", prompts.widened)),
        );
        notes
    }
}
