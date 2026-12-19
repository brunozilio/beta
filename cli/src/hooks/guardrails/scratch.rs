use super::workspace::{SCRATCH, resolve, within};
use sdk::{Attempt, Past};

pub(super) struct Scratch;

impl Scratch {
    pub(super) fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        let shared = |path: &&String| {
            let path = resolve(attempt.root, path);
            let scratch = SCRATCH.iter().any(|folder| within(folder, &path));
            scratch && !within(attempt.root, &path)
        };
        match attempt.paths.iter().find(shared) {
            None => Ok(()),
            Some(path) => Err(format!(
                "{path} is on the computer, outside the sandbox the commands run in, whose /tmp is another one; keep the file inside the workspace {}",
                attempt.root
            )),
        }
    }
}

#[cfg(test)]
mod tests;
