use super::workspace::{self, Prepared, prepare};
use builtin::memory;
use builtin::project::trust;
use builtin::store::Store;
use json::Value;
use sdk::Provider;
use sdk::hook::Hook;
use sdk::ports::Files;
use std::sync::Arc;
use words::tr;

pub(crate) fn unattended(
    store: &dyn Store,
    home: &str,
    (providers, secrets): (&[Arc<dyn Provider>], &[String]),
    opted: bool,
) -> Result<Prepared, String> {
    let root = workspace::current()?;
    let user = store.config()?.unwrap_or(Value::Null);
    let trusted = unasked(&local::files::Files, &user, &root, opted);
    let mut prepared = prepare(store, home, (providers, secrets), (root, trusted))?;
    if !trusted {
        prepared.problems.push(left_out());
    }
    Ok(prepared)
}

fn left_out() -> String {
    tr!(
        "this folder is not trusted, so the skills, agents, settings, hooks and memory of its repositories were left out; pass --trust-workspace with -p to use them, only where you know where its files came from"
    )
    .to_string()
}

const MEMORY: &str = "memory";

pub(crate) fn forgetful(hooks: &mut Vec<Box<dyn Hook>>, folders: &[String]) {
    if folders.is_empty() {
        hooks.retain(|hook| hook.name() != MEMORY);
    }
}

fn unasked(files: &dyn Files, user: &Value, root: &str, opted: bool) -> bool {
    opted || !needed(files, user, root)
}

fn needed(files: &dyn Files, user: &Value, root: &str) -> bool {
    let remembered = format!("{}/{}", memory::folder(root), memory::INDEX);
    let brought =
        trust::brings(files, &workspace::folders(files, root)) || files.exists(&remembered);
    !trust::trusted(user, root) && brought
}

#[cfg(test)]
mod tests;
