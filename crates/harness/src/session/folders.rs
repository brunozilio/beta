use super::Session;

impl Session<'_> {
    pub fn add_folder(&mut self, folder: &str) -> bool {
        if self.folders.iter().any(|added| added == folder) {
            return false;
        }
        self.fire(&sdk::hook::Event::FolderAdded { folder });
        self.folders.push(folder.to_string());
        true
    }

    pub(super) fn recall_folders(&mut self, kept: Vec<String>) -> Vec<String> {
        let added = kept.into_iter().filter(|folder| self.add_folder(folder));
        added.collect()
    }

    pub fn folders(&self) -> &[String] {
        &self.folders
    }
}
