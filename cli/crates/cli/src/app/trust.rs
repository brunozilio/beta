use super::workspace::{self, Prepared, prepare};
use crate::screen::{GRACE, Ui, lock};
use builtin::memory;
use builtin::project::trust;
use builtin::store::Store;
use json::Value;
use sdk::Provider;
use sdk::hook::Hook;
use sdk::ports::Files;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use ui::terminal::{Out, Watched};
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

pub(super) fn prepared(
    ui: &Ui<Out>,
    store: &dyn Store,
    (home, providers, secrets): (&str, &[Arc<dyn Provider>], &[String]),
    asking: bool,
) -> Result<Prepared, String> {
    let root = workspace::current()?;
    let trusted = decided(ui, store, (home, &root), asking)?;
    let mut prepared = prepare(store, home, (providers, secrets), (root, trusted))?;
    if !trusted {
        prepared.problems.push(untrusted());
    }
    Ok(prepared)
}

pub(crate) fn decided(
    ui: &Ui<Out>,
    store: &dyn Store,
    (home, root): (&str, &str),
    asking: bool,
) -> Result<bool, String> {
    let user = store.config()?.unwrap_or(Value::Null);
    if !needed(&local::files::Files, &user, root) {
        return Ok(true);
    }
    if !asking {
        return Ok(unasked(&local::files::Files, &user, root, false));
    }
    if !asked(ui, root, GRACE)? {
        return Ok(false);
    }
    store.save_config(&trust::trusting(&user, root))?;
    crate::trail::by_hand(Path::new(home), "trust", &[("workspace", root)]);
    Ok(true)
}

pub(crate) fn already(store: &dyn Store, root: &str) -> Result<bool, String> {
    let user = store.config()?.unwrap_or(Value::Null);
    Ok(!needed(&local::files::Files, &user, root))
}

pub(crate) fn keep(store: &dyn Store, home: &str, root: &str) -> Result<(), String> {
    let user = store.config()?.unwrap_or(Value::Null);
    store.save_config(&trust::trusting(&user, root))?;
    crate::trail::by_hand(Path::new(home), "trust", &[("workspace", root)]);
    Ok(())
}

pub(crate) fn asked<W: Write>(ui: &Ui<W>, root: &str, grace: Duration) -> Result<bool, String> {
    let warning = tr!(
        "Its repositories bring skills, agents, settings, hooks or memory in {}/, and hooks run commands on this computer. Trust it only if you know where its files came from.",
        toolbox::brand::folder()
    );
    let choices = [tr!("Yes, trust this folder"), tr!("No, open without them")];
    let title = tr!("Do you trust the files in this folder?");
    let body = [root, "", warning.as_str()];
    let picked = lock(ui).propose(title, &body, (&choices, grace), &mut || false)?;
    Ok(picked == Watched::Picked(0))
}

fn untrusted() -> String {
    tr!(
        "this folder is not trusted, so the skills, agents, settings, hooks and memory of its repositories were left out; open {} here again to be asked",
        sys::brand::name()
    )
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
