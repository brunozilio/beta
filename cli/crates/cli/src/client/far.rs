use super::asked::Wanted;
use super::attached::{Attached, finished};
use super::place::{Place, begun};
use crate::app::{front, launcher, machine, trust, workspace};
use crate::screen::{GRACE, Screen};
use builtin::store::Store;
use remote::relay::{self, Relay};
use remote::{Far, process};
use std::env;
use std::io::{self, BufReader};
use std::path::Path;

pub fn run(home: &str, asked: Wanted) -> Result<(), String> {
    let (store, _) = machine::stores(home);
    machine::speak(&store);
    local::private_folder(Path::new(home))?;
    remote::files::prepare(Path::new(home))?;
    let far = Far {
        home: home.into(),
        destination: asked.destination,
        identity: asked.identity,
        folder: asked.folder,
    };
    let (viewer, arrived) = far.connect(true)?;
    let ui = front::opened();
    if !arrived.trusted && trust::asked(&ui, &arrived.root, GRACE)? {
        viewer.trust()?;
    }
    let session = begun(&viewer, &arrived.root, &asked.resume)?;
    let screen = Screen::new(ui);
    let mut attached = Attached {
        screen: &screen,
        home,
        place: Place::There(far),
        viewer,
        session,
        root: arrived.root,
    };
    let ended = attached.run()?;
    finished(&attached, ended);
    Ok(())
}

fn root(folder: &str) -> Result<String, String> {
    let home = env::var("HOME").unwrap_or_default();
    let folder = folder.strip_prefix("~/").unwrap_or(folder);
    let wanted = match folder {
        "" | "~" => home.into(),
        folder => Path::new(&home).join(folder),
    };
    env::set_current_dir(&wanted)
        .map_err(|e| format!("cannot open the folder {}: {e}", wanted.display()))?;
    workspace::current()
}

fn linked(home: &str) -> Result<(), String> {
    let path = Path::new(home);
    local::private_folder(path)?;
    let variable = remote::folder_variable();
    let root = root(&env::var(&variable).unwrap_or_default())?;
    let (store, _) = machine::stores(home);
    let trusted = trust::already(&store, &root)?;
    process::ensure(path)?;
    let mut environment = launcher::inherited();
    environment.retain(|(name, _)| *name != variable);
    let (trusting, kept) = (root.clone(), home.to_string());
    Relay {
        home: path,
        root: &root,
        trusted,
        environment,
        trust: Box::new(move || trust::keep(&store as &dyn Store, &kept, &trusting)),
    }
    .run(BufReader::new(io::stdin()), io::stdout())
}

pub fn link(home: &str) -> Result<(), String> {
    linked(home).or_else(|problem| {
        relay::refused(io::stdout(), &problem).map_err(|e| format!("cannot answer: {e}"))
    })
}
