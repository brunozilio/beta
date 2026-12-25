use super::linked::worktrees;
use super::places::{bound, hidden, under};
use super::posture::{shut, written};
use super::{Posture, Sandbox};
use std::fs;
use std::path::{Path, PathBuf};
use toolbox::worktree::linked;

impl Sandbox {
    fn task(&self) -> Option<PathBuf> {
        let root = Path::new(&self.root);
        let real = fs::canonicalize(root).ok()?;
        let mut homes = self
            .hidden
            .iter()
            .filter_map(|home| fs::canonicalize(home).ok());
        let logs = homes.find_map(|home| toolbox::tasks::logs(&home, root));
        logs.filter(|_| real == root)
    }

    pub fn holds_task(&self) -> bool {
        self.task().is_some()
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
        if let Some(logs) = &task {
            let (brought, commons) = worktrees(root, logs)?;
            mounts.extend(brought);
            let commons = commons.iter().map(|each| each.to_string_lossy());
            shared = commons.collect::<Vec<_>>().join("\n");
        } else if let Some(found) = linked(root) {
            mounts.push(bound(&found.common.to_string_lossy(), false)?);
        }
        mounts.extend(self.masks(task.is_some())?);
        for folder in self.brought() {
            mounts.push(bound(folder, true)?);
        }
        if self.posture != Posture::Open {
            mounts = mounts.into_iter().map(shut).collect();
        }
        if self.posture == Posture::Draft {
            mounts.push(written(root)?);
        }
        Ok((mounts, shared))
    }
}
