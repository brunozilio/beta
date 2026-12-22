use super::Sandbox;
use super::linked::{linked, worktrees};
use super::places::{bound, hidden, under};
use std::fs;
use std::path::Path;

impl Sandbox {
    fn task(&self) -> bool {
        let root = Path::new(&self.root);
        let real = fs::canonicalize(root).is_ok_and(|real| real == root);
        real && self.hidden.iter().any(|home| {
            fs::canonicalize(home).is_ok_and(|home| toolbox::tasks::holding(&home, root).is_some())
        })
    }

    fn masks(&self, task: bool) -> Result<Vec<String>, String> {
        let mut masks = Vec::new();
        for folder in &self.hidden {
            let real = fs::canonicalize(folder).map(|real| real.to_string_lossy().into_owned());
            for each in std::iter::once(folder.clone()).chain(real.ok()) {
                if under(&each, &self.root) && !task {
                    return Err(format!(
                        "the sandbox cannot hold {}, which is inside {each}, where the program keeps its own settings and sign-ins; open the session in a project folder",
                        self.root
                    ));
                }
                if under(&self.root, &each) && !masks.contains(&each) {
                    masks.push(each);
                }
            }
        }
        masks.iter().map(|folder| hidden(folder)).collect()
    }

    pub(super) fn mounted(&self) -> Result<(Vec<String>, String), String> {
        let task = self.task();
        let root = Path::new(&self.root);
        let mut mounts = vec![bound(&self.root, false)?];
        let mut shared = String::new();
        if task {
            let (brought, commons) = worktrees(root)?;
            mounts.extend(brought);
            let commons = commons.iter().map(|each| each.to_string_lossy());
            shared = commons.collect::<Vec<_>>().join("\n");
        } else if let Some(found) = linked(root) {
            mounts.push(bound(&found.common.to_string_lossy(), false)?);
        }
        mounts.extend(self.masks(task)?);
        for folder in &self.settings.mounts {
            mounts.push(bound(folder, true)?);
        }
        Ok((mounts, shared))
    }
}
