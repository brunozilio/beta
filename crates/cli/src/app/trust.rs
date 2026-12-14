use super::workspace::{self, Prepared, prepare};
use crate::screen::{Ui, lock};
use builtin::project::trust;
use builtin::store::Store;
use json::Value;
use sdk::Provider;
use sdk::ports::Files;
use std::sync::Arc;
use ui::terminal::Out;
use words::tr;

pub(super) fn prepared(
    ui: &Ui<Out>,
    store: &dyn Store,
    (home, providers, secrets): (&str, &[Arc<dyn Provider>], &[String]),
    asking: bool,
) -> Result<Prepared, String> {
    let root = workspace::current()?;
    let trusted = decided(ui, store, &root, asking)?;
    let mut prepared = prepare(store, home, (providers, secrets), (root, trusted))?;
    if !trusted {
        prepared.problems.push(untrusted());
    }
    Ok(prepared)
}

fn decided(ui: &Ui<Out>, store: &dyn Store, root: &str, asking: bool) -> Result<bool, String> {
    if !asking {
        return Ok(true);
    }
    let user = store.config()?.unwrap_or(Value::Null);
    if !needed(&local::files::Files, &user, root) {
        return Ok(true);
    }
    let warning = tr!(
        "Its repositories bring skills, agents, settings or hooks in {}/, and hooks run commands on this computer. Trust it only if you know where its files came from.",
        toolbox::brand::folder()
    );
    let choices = [tr!("Yes, trust this folder"), tr!("No, open without them")];
    let title = tr!("Do you trust the files in this folder?");
    let picked = lock(ui).choose(title, &[root, "", &warning], &choices)?;
    if picked != Some(0) {
        return Ok(false);
    }
    store.save_config(&trust::trusting(&user, root))?;
    Ok(true)
}

fn untrusted() -> String {
    tr!(
        "this folder is not trusted, so the skills, agents, settings and hooks of its repositories were left out; open {} here again to be asked",
        sys::brand::name()
    )
}

fn needed(files: &dyn Files, user: &Value, root: &str) -> bool {
    !trust::trusted(user, root) && trust::brings(files, &workspace::folders(files, root))
}

#[cfg(test)]
mod tests;
