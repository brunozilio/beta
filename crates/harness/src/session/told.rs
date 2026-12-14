use super::Session;

#[derive(Debug)]
pub(crate) struct Told {
    advisor: bool,
    pub(super) widened: Vec<String>,
}

impl Told {
    pub(super) fn fresh() -> Self {
        Told {
            advisor: false,
            widened: Vec::new(),
        }
    }

    pub(super) fn unknown() -> Self {
        Told {
            advisor: false,
            widened: Vec::new(),
        }
    }
}

impl Session<'_> {
    pub(super) fn settled(&mut self) -> Vec<String> {
        let mut notes = Vec::new();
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
