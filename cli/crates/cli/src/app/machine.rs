use super::workspace::Prepared;
use access::Permission;
use builtin::store::{JsonFiles, JsonVault, Personal, PersonalStore, Source, Store, Unlent};
use builtin::tools::connector::Service;
use builtin::tools::connector::granted::Grants;
use builtin::tools::connector::variables;
use commands::App;
use json::Value;
use remote::audit::By;
use sdk::Platform;
use sdk::ports::{Environment, Vault};
use std::env;
use std::path::Path;

pub(super) const UNATTENDED: [&str; 3] = ["agent", "daemon", "watch"];

pub(crate) fn home() -> Result<String, String> {
    let variable = remote::process::home_variable();
    if let Ok(chosen) = env::var(&variable) {
        return Ok(chosen);
    }
    let home = env::var("HOME")
        .map_err(|_| format!("set HOME or {variable} to choose where the settings live"))?;
    Ok(format!("{home}/{}", sys::brand::home()))
}

pub(crate) fn speak(store: &dyn Store) {
    let user = store.config().ok().flatten();
    let language = user.as_ref().and_then(|user| user.get("language"));
    words::choose(language.and_then(json::Value::as_str).unwrap_or_default());
}

pub(crate) fn personal() -> Option<Personal> {
    let given = env::var_os(remote::process::person())?;
    let read = Personal::read(&given.to_string_lossy());
    Some(read.unwrap_or_default())
}

pub(crate) fn grants() -> Grants {
    personal().map(|person| person.grants).unwrap_or_default()
}

pub(crate) fn lent(home: &str, services: &[Service]) -> Vec<String> {
    let Some(person) = personal() else {
        return Vec::new();
    };
    unowned(&person, &person.store(&local::files::Files, home), services)
}

fn unowned(person: &Personal, store: &PersonalStore, services: &[Service]) -> Vec<String> {
    let named = services.iter().map(|each| each.name.clone());
    let server =
        |name: &String| !person.tools || store.source("connectors", name) == Ok(Source::Server);
    named.filter(server).collect()
}

pub(crate) fn stored(home: &str) -> Vec<Box<dyn sdk::Hook>> {
    builtin::store::hooks(home, personal().as_ref())
}

pub(crate) fn reached(person: Option<&Personal>, by: &By) -> (bool, bool) {
    let limited = person.is_some_and(|person| !person.manages);
    if UNATTENDED.contains(&by.via) {
        return (limited, false);
    }
    let manages = by.who.may(Permission::Manage);
    let own = person.map_or(manages, |person| person.id == by.who.id);
    (limited || !manages, !own)
}

pub(crate) fn browser_home(person: Option<&Personal>, home: &str) -> Option<browser::Home> {
    match person {
        None => Some(browser::Home::own(Path::new(home))),
        Some(person) if person.tools && !person.folder.is_empty() => {
            Some(browser::Home::lent(Path::new(&person.folder)))
        }
        Some(_) => None,
    }
}

pub(crate) fn seat(app: &mut App, by: &By) {
    (app.limited, app.visiting) = reached(personal().as_ref(), by);
}

pub(crate) enum Settings {
    Server(JsonFiles<'static>),
    Person(Box<PersonalStore<'static>>),
}

impl Settings {
    fn held(&self) -> &dyn Store {
        match self {
            Settings::Server(store) => store,
            Settings::Person(store) => store.as_ref(),
        }
    }
}

impl Store for Settings {
    fn config(&self) -> Result<Option<Value>, String> {
        self.held().config()
    }

    fn save_config(&self, config: &Value) -> Result<(), String> {
        self.held().save_config(config)
    }

    fn location(&self) -> String {
        self.held().location()
    }
}

pub(crate) fn stores(home: &str) -> (Settings, Box<dyn Vault>) {
    let files = &local::files::Files;
    match personal() {
        Some(person) => (
            Settings::Person(Box::new(person.store(files, home))),
            Box::new(person.vault(files, home)),
        ),
        None => {
            let vault = JsonVault {
                files,
                home: home.to_string(),
            };
            (Settings::Server(kept(home)), Box::new(vault))
        }
    }
}

pub(crate) fn kept(home: &str) -> JsonFiles<'static> {
    builtin::store::kept(&local::files::Files, home)
}

pub(crate) fn unlent<'a>(real: &'a dyn Environment, prepared: &Prepared) -> Unlent<'a> {
    let person = personal().filter(|person| !person.manages);
    let lent = person.map(|person| {
        let tools = person.shared && !person.tools;
        let mut names = prepared.lending.to_vec();
        if tools {
            let listed = prepared.config.get("connectors").and_then(Value::as_array);
            names.extend(listed.unwrap_or_default().iter().flat_map(variables));
        }
        names
    });
    Unlent { real, lent }
}

pub(crate) fn platform() -> Platform {
    Platform {
        os: env::consts::OS.to_string(),
        arch: env::consts::ARCH.to_string(),
    }
}

#[cfg(test)]
mod tests;
