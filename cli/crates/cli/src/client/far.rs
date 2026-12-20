use super::attached::{Attached, Ended};
use super::place::Place;
use crate::app::{farewell, front, launcher, machine, trust, workspace};
use crate::screen::{GRACE, Screen};
use builtin::store::Store;
use remote::relay::{self, Relay};
use remote::{Far, Task, process};
use std::env;
use std::io::{self, BufReader};
use std::path::Path;
use words::tr;

const ON: &str = "on";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    destination: String,
    identity: Option<String>,
    folder: String,
    resume: String,
}

fn help() -> String {
    tr!(
        "{0} on <user@server> [folder] opens a session of the {0} on that server from this terminal, over SSH, with what you type drawn at once; -i <key> picks the SSH key and --resume <id> continues a session.",
        sys::brand::name()
    )
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    let [first, rest @ ..] = args else {
        return Ok(None);
    };
    if first != ON {
        return Ok(None);
    }
    let mut asked = Asked::default();
    let mut plain = Vec::new();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "-i" => asked.identity = Some(words.next().ok_or_else(help)?.clone()),
            "--resume" => asked.resume = words.next().ok_or_else(help)?.clone(),
            option if option.starts_with('-') => return Err(help()),
            _ => plain.push(word.clone()),
        }
    }
    let mut plain = plain.into_iter();
    asked.destination = plain.next().filter(|to| reaches(to)).ok_or_else(help)?;
    asked.folder = plain.next().unwrap_or_default();
    match plain.next() {
        Some(_) => Err(help()),
        None => Ok(Some(asked)),
    }
}

fn reaches(destination: &str) -> bool {
    let odd = |c: char| c.is_whitespace() || c.is_control();
    !destination.is_empty() && !destination.contains(odd)
}

pub fn run(home: &str, asked: Asked) -> Result<(), String> {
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
    let live = viewer.sessions()?;
    let session = if live.iter().any(|each| each.id == asked.resume) {
        asked.resume
    } else {
        viewer.start(&Task {
            workspace: &arrived.root,
            resume: &asked.resume,
            prompt: "",
            held: true,
        })?;
        viewer.started()?
    };
    let screen = Screen::new(ui);
    let mut attached = Attached {
        screen: &screen,
        place: Place::There(far),
        viewer,
        session,
        root: arrived.root,
    };
    if attached.run()? == Ended::Over {
        let continued = attached.place.continued(&attached.session);
        screen.farewell(farewell::left(&screen.lent_theme(), &continued));
    }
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

#[cfg(test)]
mod tests;
