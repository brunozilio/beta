//! What the editor offers while typing, and sessions side by side.

use crate::root::Root;
use desk::draft::Completing;
use desk::git;

const SUGGESTED: usize = 8;

impl Root {
    /// Commands for a / at the start of the line, files of the worktree for an @.
    pub fn suggestions(&self) -> Vec<(String, String)> {
        let Some(tab) = self.tab() else {
            return Vec::new();
        };
        let Some((kind, typed)) = self.draft.completing() else {
            return Vec::new();
        };
        let typed = typed.to_lowercase();
        match kind {
            Completing::Command => tab
                .menu
                .iter()
                .filter(|(name, _)| name.trim_start_matches('/').starts_with(&typed))
                .take(SUGGESTED)
                .map(|(name, about)| (name.trim_start_matches('/').to_string(), about.clone()))
                .collect(),
            Completing::Mention => self
                .files
                .get(&tab.root)
                .into_iter()
                .flatten()
                .filter(|path| path.to_lowercase().contains(&typed))
                .take(SUGGESTED)
                .map(|path| (path.clone(), String::new()))
                .collect(),
        }
    }

    /// Reads the files of the session's worktree once, for the @ mentions.
    pub fn know_files(&mut self) {
        let Some(root) = self.tab().map(|tab| tab.root.clone()) else {
            return;
        };
        if !self.files.contains_key(&root) {
            self.files.insert(root.clone(), git::files(&root));
        }
    }

    /// Shows the session opened before this one beside it, or closes the split.
    pub fn toggle_split(&mut self) {
        self.split = match self.split {
            Some(_) => None,
            None if self.tabs.len() > 1 => Some(if self.active == 0 { 1 } else { self.active - 1 }),
            None => None,
        };
    }
}
