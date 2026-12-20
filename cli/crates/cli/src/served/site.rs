use super::board::{Boarding, opened};
use super::company;
use super::directory::{Kept, standing};
use super::ledger::Signed;
use crate::app::launcher;
use access::Principal;
use board::Board;
use builtin::store::Store;
use httpd::Server;
use json::Value;
use remote::audit::By;
use remote::daemon::{Team, Web};
use remote::{audit, files, journal, people};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use web::{Door, Provisioned, Reached, Site, Terminals};

const KEPT: &str = "web.json";
const SHORTEST: usize = 32;
const ADDRESS: &str = "127.0.0.1:4749";
const PROJECTS: &str = "projects";

pub struct Settings {
    pub address: String,
    pub url: Option<String>,
    pub team: Team,
}

pub fn settings(config: &Value) -> Settings {
    let server = config.get("server");
    let text = |name: &str| {
        let found = server.and_then(|server| server.get(name));
        let found = found.and_then(Value::as_str).map(str::trim);
        found.filter(|text| !text.is_empty()).map(str::to_string)
    };
    let url = text("url").map(|url| url.trim_end_matches('/').to_string());
    let folders = server.and_then(|server| server.get("folders"));
    let folders = folders.and_then(Value::as_array).unwrap_or_default();
    let signed = server.is_some_and(|server| server.get("sso").is_some());
    let private = match text("sessions").as_deref() {
        Some("all") => false,
        Some(_) => true,
        None => signed,
    };
    Settings {
        team: Team {
            private,
            folders: folders
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
        },
        address: text("address").unwrap_or_else(|| ADDRESS.to_string()),
        url,
    }
}

pub(super) fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn provisioning(user: &Value) -> Option<String> {
    let given = user.get("server")?.get("scim")?.as_str()?.trim();
    (!given.is_empty()).then(|| given.to_string())
}

fn configured(home: &Path) -> Value {
    let (store, _) = crate::app::machine::stores(&home.to_string_lossy());
    store.config().ok().flatten().unwrap_or(Value::Null)
}

pub fn team(home: &str) -> Team {
    settings(&configured(Path::new(home))).team
}

pub fn published(user: Value, url: &str) -> Value {
    let without = |value: &Value, name: &str| -> Vec<(String, Value)> {
        let fields = value.as_object().unwrap_or_default().iter();
        fields.filter(|(each, _)| each != name).cloned().collect()
    };
    let mut server = without(user.get("server").unwrap_or(&Value::Null), "url");
    server.push(("url".to_string(), Value::String(url.to_string())));
    let mut fields = without(&user, "server");
    fields.push(("server".to_string(), Value::Object(server)));
    Value::Object(fields)
}

pub(super) fn projects(home: &Path, own: Option<String>) -> Result<String, String> {
    let base = own
        .map(PathBuf::from)
        .or_else(|| home.parent().map(Path::to_path_buf));
    let folder = base.unwrap_or_else(|| home.to_path_buf()).join(PROJECTS);
    if home.starts_with(&folder) {
        return Err(format!(
            "{} holds {}, where the program keeps its own settings and sign-ins; set server.folders in config.json to the folders the server works in",
            folder.display(),
            home.display()
        ));
    }
    std::fs::create_dir_all(&folder).map_err(|error| {
        format!(
            "cannot make {} ({error}); set server.folders in config.json to the folders the server works in",
            folder.display()
        )
    })?;
    Ok(folder.to_string_lossy().into_owned())
}

pub fn remember(home: &Path, on: bool) -> Result<(), String> {
    let value = Value::Object(vec![("on".to_string(), Value::Bool(on))]);
    files::store(home, KEPT, &value)
}

fn remembered(home: &Path) -> bool {
    files::load(home, KEPT).get("on") == Some(&Value::Bool(true))
}

struct Running {
    server: Server,
    board: Option<Arc<Board>>,
    url: String,
}

pub type Given = (String, Vec<(String, String)>);

pub struct Served {
    home: PathBuf,
    pub door: Door,
    directory: Arc<Kept>,
    running: Mutex<Option<Running>>,
}

impl Served {
    pub fn new(home: &str) -> Served {
        let home = PathBuf::from(home);
        let identity = people::Keyed { home: home.clone() };
        let people = Arc::new(identity);
        let door = Door::new(people.clone())
            .passkeys(people)
            .remembering(Arc::new(Signed { home: home.clone() }));
        let directory = Arc::new(Kept::new(home.clone()));
        directory.enforce(provisioning(&configured(&home)).is_some());
        let door = door.standing(standing(Arc::clone(&directory)));
        Served {
            home,
            door,
            directory,
            running: Mutex::new(None),
        }
    }

    fn running(&self) -> MutexGuard<'_, Option<Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn begin(&self) {
        if remembered(&self.home)
            && let Err(problem) = self.start(None)
        {
            journal::note(&self.home, &problem);
        }
    }

    fn provisioned(&self, user: &Value) -> Result<Option<Provisioned>, String> {
        let name = provisioning(user);
        self.directory.enforce(name.is_some());
        let Some(name) = name else {
            return Ok(None);
        };
        let token = variable(&name).ok_or(format!(
            "server.scim names the variable {name}, which is not set"
        ))?;
        if token.len() < SHORTEST {
            return Err(format!(
                "the token in {name} must have at least {SHORTEST} characters"
            ));
        }
        Ok(Some(Provisioned {
            token,
            directory: self.directory.clone(),
        }))
    }

    fn workspace(&self, user: &Value) -> Result<String, String> {
        match settings(user).team.folders.into_iter().next() {
            Some(first) => Ok(first),
            None => projects(&self.home, variable("HOME")),
        }
    }

    fn terminals(&self, root: String) -> Terminals {
        let home = self.home.clone();
        Terminals::new(Arc::new(move |person: &Principal| {
            let socket = remote::seated(&home, person)?;
            let root = root.clone();
            Ok(Reached { root, socket })
        }))
    }

    fn boarded(&self, (workspace, environment): Given) -> Option<Arc<Board>> {
        let board = opened(&self.home, &workspace, environment);
        let noted = |problem: String| journal::note(&self.home, &problem);
        board.map_err(noted).ok()
    }

    pub fn open_in(&self, given: Option<Given>) -> Result<String, String> {
        let url = self.start(given)?;
        remember(&self.home, true)?;
        let code = self.door.code(Principal::owner())?;
        Ok(format!("{url}/#code={code}"))
    }

    fn start(&self, given: Option<Given>) -> Result<String, String> {
        let mut running = self.running();
        if let Some(running) = running.as_ref() {
            return Ok(running.url.clone());
        }
        let home = self.home.to_string_lossy();
        let (store, _) = crate::app::machine::stores(&home);
        crate::app::machine::speak(&store);
        let user = store.config()?.unwrap_or(Value::Null);
        let Settings { address, url, team } = settings(&user);
        let sign_on = company::sign_on(&self.home, &user, url.as_deref())?;
        let given = match given {
            Some(given) => given,
            None => (self.workspace(&user)?, launcher::inherited()),
        };
        let root = given.0.clone();
        let provisioned = self.provisioned(&user)?;
        let board = self.boarded(given);
        let shown = board
            .clone()
            .map(|board| Arc::new(Boarding(board)) as web::Boarded);
        let home = self.home.clone();
        let noted = move |who: Option<&Principal>, what: &str| match who {
            Some(who) => By {
                who: who.clone(),
                via: "web",
            }
            .note(&home, what, &[]),
            None => audit::note(&home, ("", ""), what, &[("via", "web")]),
        };
        let server = web::serve(Site {
            address,
            url: url.clone(),
            door: self.door.clone(),
            sign_on,
            provisioned,
            noted: Box::new(noted),
            board: shown,
            terminals: Some(self.terminals(root)),
            private: team.private,
        });
        let server = match server {
            Ok(server) => server,
            Err(problem) => {
                if let Some(board) = board {
                    board.stop();
                }
                return Err(problem);
            }
        };
        let url = url.unwrap_or_else(|| format!("http://127.0.0.1:{}", server.port));
        journal::note(&self.home, &format!("serving the web on {url}"));
        *running = Some(Running {
            server,
            board,
            url: url.clone(),
        });
        Ok(url)
    }
}

impl Web for Served {
    fn open(&self) -> Result<String, String> {
        self.open_in(None)
    }

    fn close(&self) {
        if let Some(running) = self.running().take() {
            running.server.stop();
            if let Some(board) = running.board {
                board.stop();
            }
            journal::note(&self.home, "stopped serving the web");
        }
    }

    fn running(&self) -> Option<String> {
        self.running().as_ref().map(|running| running.url.clone())
    }
}

#[cfg(test)]
mod tests;
