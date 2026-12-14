use super::{Copied, FLOW, copy};
use crate::hooks::guardrails::keep_out_of_git;
use sdk::ports::Files;

pub const SETTINGS: &str = "{\n  \"connectors\": [],\n  \"hooks\": [],\n  \"environment\": [],\n  \"lsp\": {},\n  \"worktree_exceptions\": []\n}\n";

pub fn init(files: &dyn Files, root: &str) -> Result<Copied, String> {
    let root = root.trim_end_matches('/');
    let folder = toolbox::brand::folder();
    let mut made = Copied::default();
    let ignore = format!("{folder}/.gitignore");
    let full = format!("{root}/{ignore}");
    let before = files.read(&full).ok();
    keep_out_of_git(files, root);
    let after = files.read(&full).ok();
    if after.is_none() {
        return Err(format!(
            "could not write {full}; check that the folder can be written"
        ));
    }
    note(&mut made, ignore, before == after);
    let settings = format!("{folder}/settings.json");
    let full = format!("{root}/{settings}");
    let had = files.exists(&full);
    if !had {
        files.write(&full, SETTINGS)?;
    }
    note(&mut made, settings, had);
    let copied = copy(files, root, &FLOW)?;
    made.written.extend(copied.written);
    made.kept.extend(copied.kept);
    Ok(made)
}

fn note(made: &mut Copied, path: String, kept: bool) {
    match kept {
        true => made.kept.push(path),
        false => made.written.push(path),
    }
}

#[cfg(test)]
mod tests;
