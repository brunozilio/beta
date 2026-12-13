use super::Session;

fn named(home: &str, root: &str, given: &str) -> Result<String, String> {
    let given = given.trim().trim_matches(['\'', '"']);
    if given.is_empty() {
        return Err("name the folder to add: /add-dir <folder>".to_string());
    }
    let home = home.trim_end_matches('/');
    let path = match given.strip_prefix('~') {
        None if given.starts_with('/') => given.to_string(),
        None => format!("{}/{given}", root.trim_end_matches('/')),
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
            format!("{home}{rest}")
        }
        Some(_) => {
            return Err(format!(
                "{given} is not a folder this program can find; name it by its absolute path"
            ));
        }
    };
    Ok(path)
}

fn within(folder: &str, path: &str) -> bool {
    path == folder || folder == "/" || path.starts_with(&format!("{folder}/"))
}

impl Session<'_> {
    pub fn add_folder(&mut self, given: &str) -> Result<String, String> {
        let files = self.host.files;
        let home = self.host.env.var("HOME").unwrap_or_default();
        let path = named(&home, &self.host.root, given)?;
        let folder = files.real(&path);
        if files.list(&folder).is_err() {
            return Err(format!(
                "{folder} is not a folder; name a folder that exists"
            ));
        }
        let root = files.real(&self.host.root);
        if within(&root, &folder) {
            return Err(format!("{folder} is already inside the workspace {root}"));
        }
        if self.folders.iter().any(|added| within(added, &folder)) {
            return Err(format!("{folder} is already part of the workspace"));
        }
        self.log().widened(&self.id, &folder)?;
        self.widen(&folder);
        self.told.widened.push(folder.clone());
        Ok(folder)
    }

    fn widen(&mut self, folder: &str) {
        for guardrail in &self.parts.guardrails {
            guardrail.widen(folder, self.host.files);
        }
        self.folders.push(folder.to_string());
    }

    pub(super) fn recall_folders(&mut self, id: &str) -> Vec<String> {
        let kept = self.log().folders(id);
        let files = self.host.files;
        let fresh = |folder: &String| files.list(folder).is_ok();
        let found: Vec<String> = kept.into_iter().filter(fresh).collect();
        let new: Vec<String> = found
            .into_iter()
            .filter(|folder| !self.folders.contains(folder))
            .collect();
        for folder in &new {
            self.widen(folder);
        }
        new
    }

    pub(super) fn keep_folders(&self) {
        for folder in &self.folders {
            let _ = self.log().widened(&self.id, folder);
        }
    }

    pub(super) fn folder_notes(&self, folders: &[String]) -> String {
        let note = |folder: &String| format!("{} {folder}", self.parts.prompts.widened);
        folders.iter().map(note).collect::<Vec<_>>().join("\n")
    }

    pub fn folders(&self) -> &[String] {
        &self.folders
    }
}
