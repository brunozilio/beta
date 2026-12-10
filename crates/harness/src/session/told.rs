use super::Session;
use std::sync::atomic::Ordering;

const DEFAULT_MODE: usize = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Told {
    mode: Option<usize>,
    advisor: bool,
}

impl Told {
    pub(super) fn fresh() -> Self {
        Told {
            mode: Some(DEFAULT_MODE),
            advisor: false,
        }
    }

    pub(super) fn unknown() -> Self {
        Told {
            mode: None,
            advisor: false,
        }
    }
}

impl Session<'_> {
    pub(super) fn settled(&mut self) -> Vec<String> {
        let texts = &self.parts.prompts;
        let at = self.mode.load(Ordering::SeqCst) % self.parts.modes.len().max(1);
        let mut notes = Vec::new();
        if self.told.mode != Some(at) {
            let mode = self.parts.mode_at(at);
            let mut note = format!("{} {}.", texts.mode, mode.name());
            if !mode.instructions().is_empty() {
                note = format!("{note}\n\n{}", mode.instructions());
            }
            notes.push(note);
            self.told.mode = Some(at);
        }
        let advisor = self.saved.advisor;
        if self.told.advisor != advisor {
            let note = if advisor {
                texts.advisor_guidance
            } else {
                texts.advisor_off
            };
            notes.push(note.to_string());
            self.told.advisor = advisor;
        }
        notes
    }
}
