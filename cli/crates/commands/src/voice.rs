use harness::Session;
use json::Value;

pub const SECTION: &str = "voice";
pub const NAMES: [&str; 3] = ["pm_santa", "pm_alex", "pf_dora"];
const NAME: &str = "name";
const RUNS: &str = "runs";
const HERE: &str = "local";
const SERVER: &str = "server";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Here,
    Server,
}

impl Place {
    pub fn key(self) -> &'static str {
        match self {
            Place::Here => HERE,
            Place::Server => SERVER,
        }
    }

    pub fn from_key(key: &str) -> Place {
        match key {
            SERVER => Place::Server,
            _ => Place::Here,
        }
    }

    pub fn other(self) -> Place {
        match self {
            Place::Here => Place::Server,
            Place::Server => Place::Here,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub name: String,
    pub runs: Place,
}

pub trait Voice {
    fn on(&self) -> bool;

    fn start(&self, chosen: &Chosen) -> Result<(), String>;

    fn stop(&self);
}

pub struct Mute;

impl Voice for Mute {
    fn on(&self) -> bool {
        false
    }

    fn start(&self, _chosen: &Chosen) -> Result<(), String> {
        Err("this program cannot listen or speak here".to_string())
    }

    fn stop(&self) {}
}

pub static MUTE: Mute = Mute;

fn field<'a>(session: &'a Session, key: &str) -> Option<&'a str> {
    session.section(SECTION)?.get(key)?.as_str()
}

pub fn chosen(session: &Session) -> Chosen {
    let name = field(session, NAME).filter(|name| NAMES.contains(name));
    Chosen {
        name: name.unwrap_or(NAMES[0]).to_string(),
        runs: Place::from_key(field(session, RUNS).unwrap_or(HERE)),
    }
}

pub fn keep(session: &mut Session, chosen: &Chosen) -> Result<(), String> {
    let fields = vec![
        (NAME.to_string(), Value::String(chosen.name.clone())),
        (
            RUNS.to_string(),
            Value::String(chosen.runs.key().to_string()),
        ),
    ];
    session.set_section(SECTION, Some(Value::Object(fields)))
}

#[cfg(test)]
mod tests;
