use crate::app::workspace::{brought, repositories};
use builtin::project::trust;
use builtin::store::Store;
use builtin::workflows::{Found, Workflow, gathered};
use json::Value;
use sdk::ports::Files;
use std::env;

pub struct Loaded {
    pub folder: String,
    pub trusted: bool,
    pub found: Found,
}

pub fn here() -> Result<String, String> {
    let folder = env::current_dir().map_err(|problem| problem.to_string())?;
    Ok(folder.to_string_lossy().into_owned())
}

pub fn personal() -> String {
    env::var("HOME").unwrap_or_default()
}

pub fn loaded(home: &str, folder: Option<&str>) -> Result<Loaded, String> {
    let files = local::files::Files;
    let folder = match folder {
        Some(given) => given.to_string(),
        None => here()?,
    };
    let folder = files.real(&folder);
    let (store, _) = crate::app::startup::stores(home);
    let user = store.config()?.unwrap_or(Value::Null);
    let trusted = trust::trusted(&user, &folder);
    let folders = repositories(&files, &folder, trusted);
    let refreshed = crate::app::plugins::refreshed(home);
    let mut found = gathered(&files, &brought(home, &folders), &personal(), home);
    found.problems.extend(refreshed);
    Ok(Loaded {
        folder,
        trusted,
        found,
    })
}

impl Loaded {
    pub fn named(&self, name: &str) -> Result<&Workflow, String> {
        self.found.named(name).ok_or_else(|| {
            let known: Vec<&str> = self
                .found
                .workflows
                .iter()
                .map(|each| each.name.as_str())
                .collect();
            let untrusted = match self.trusted {
                true => String::new(),
                false => format!(
                    "; {} is not trusted, so the workflows of its repositories were left out",
                    self.folder
                ),
            };
            match known.is_empty() {
                true => format!("no workflow is named {name}{untrusted}"),
                false => format!(
                    "no workflow is named {name}; there are: {}{untrusted}",
                    known.join(", ")
                ),
            }
        })
    }

    pub fn others(&self, name: &str) -> Vec<&Workflow> {
        let others = self.found.workflows.iter();
        others.filter(|each| each.name != name).collect()
    }
}
