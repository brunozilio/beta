use super::Session;

#[derive(Debug, Default)]
pub(crate) struct Told {
    pub(super) widened: Vec<String>,
}

impl Session<'_> {
    pub(super) fn settled(&mut self) -> Vec<String> {
        let widened = std::mem::take(&mut self.told.widened);
        widened
            .iter()
            .map(|folder| format!("{} {folder}", crate::notes::WIDENED))
            .collect()
    }
}
