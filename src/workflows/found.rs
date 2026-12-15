use super::read::{DOCUMENT, Workflow, folder, read};
use sdk::ports::Files;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub workflows: Vec<Workflow>,
    pub problems: Vec<String>,
}

impl Found {
    pub fn named(&self, name: &str) -> Option<&Workflow> {
        self.workflows.iter().find(|each| each.name == name)
    }

    fn take(&mut self, more: Found) {
        for workflow in more.workflows {
            self.workflows.retain(|each| each.name != workflow.name);
            self.workflows.push(workflow);
        }
        self.problems.extend(more.problems);
    }
}

pub fn found(files: &dyn Files, root: &str) -> Found {
    let root = root.trim_end_matches('/');
    let mut found = Found::default();
    if root.is_empty() {
        return found;
    }
    let mut entries = files
        .list(&format!("{root}/{}", folder()))
        .unwrap_or_default();
    entries.sort_by(|one, other| one.path.cmp(&other.path));
    for entry in entries.into_iter().filter(|entry| entry.folder) {
        if !files.exists(&format!("{}/{DOCUMENT}", entry.path)) {
            continue;
        }
        match read(files, &entry.path) {
            Ok(workflow) => found.workflows.push(workflow),
            Err(why) => found
                .problems
                .push(format!("skipped the workflow in {}: {why}", entry.path)),
        }
    }
    found
}

pub fn gathered(files: &dyn Files, folders: &[String], personal: &str, home: &str) -> Found {
    let mut all = super::shipped::shipped(files, home);
    all.take(found(files, personal));
    for folder in folders.iter().rev() {
        all.take(found(files, folder));
    }
    all.workflows
        .sort_by(|one, other| one.name.cmp(&other.name));
    all
}

#[cfg(test)]
mod tests;
