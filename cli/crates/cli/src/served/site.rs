use super::board::{Boarding, opened};
use super::browsers::Browsers;
use super::directory::{Kept, provisioning, standing, token};
use super::documents::Documents;
use super::ledger::Signed;
use super::people::Roll;
use super::settings::{Settings, settings};
use super::{company, kept};
use crate::app::launcher;
use access::Principal;
use board::Board;
use builtin::store::Store;
use httpd::Server;
use json::Value;
use remote::audit::By;
use remote::daemon::Web;
use remote::{audit, files, journal, people};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use web::{Door, Provisioned, Reached, Site, Terminals};

const KEPT: &str = "web.json";
const PROJECTS: &str = "projects";

pub(super) fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

pub(super) fn configured(home: &Path) -> Value {
    let (store, _) = crate::app::machine::stores(&home.to_string_lossy());
    store.config().ok().flatten().unwrap_or(Value::Null)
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
type SignedOn = Arc<dyn access::SignOn>;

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
        self.directory.enforce(provisioning(user).is_some());
        let secret = |name: &str| kept::secret(&self.home, name);
        let made = token(user, &secret)?.map(|token| Provisioned {
            token,
            directory: self.directory.clone(),
        });
        Ok(made)
    }

    fn sign_on(&self, user: &Value, url: Option<&str>) -> Result<Option<SignedOn>, String> {
        let journaled = self.home.clone();
        let reach = company::Reach {
            secret: &|name: &str| kept::secret(&self.home, name),
            noted: Arc::new(move |text: &str| journal::note(&journaled, text)),
        };
        company::sign_on(user, url, reach)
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

    fn browsers(&self, board: &Arc<Board>, published: bool) -> Arc<Browsers> {
        Arc::new(Browsers {
            home: self.home.clone(),
            board: Arc::clone(board),
            published,
        })
    }

    pub fn working(&self) -> usize {
        let running = self.running();
        let board = running.as_ref().and_then(|running| running.board.as_ref());
        board.map_or(0, |board| board.working())
    }

    pub fn open_in(&self, given: Option<Given>) -> Result<String, String> {
        let url = self.start(given)?;
        remember(&self.home, true)?;
        let code = self.door.code(Principal::owner())?;
        Ok(format!("{url}/#code={code}"))
    }

    fn noted(&self) -> web::Noted {
        let home = self.home.clone();
        Box::new(move |who: Option<&Principal>, what: &str| match who {
            Some(who) => By {
                who: who.clone(),
                via: "web",
            }
            .note(&home, what, &[]),
            None => audit::note(&home, ("", ""), what, &[("via", "web")]),
        })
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
        let sign_on = self.sign_on(&user, url.as_deref())?;
        let given = match given {
            Some(given) => given,
            None => (self.workspace(&user)?, launcher::inherited()),
        };
        let root = given.0.clone();
        let provisioned = self.provisioned(&user)?;
        let board = self.boarded(given);
        let reached = board
            .as_ref()
            .map(|board| (Arc::clone(board), self.browsers(board, url.is_some())));
        let shown = reached
            .clone()
            .map(|(board, browsers)| Arc::new(Boarding { board, browsers }) as web::Boarded);
        let browsers = reached.map(|(_, browsers)| browsers as web::Reaching);
        let server = web::serve(Site {
            address,
            url: url.clone(),
            door: self.door.clone(),
            sign_on,
            provisioned,
            noted: self.noted(),
            board: shown,
            people: Some(Arc::new(Roll::at(&self.home))),
            terminals: Some(self.terminals(root)),
            browsers,
            documents: Some(Arc::new(Documents)),
            calls: web::Calls::default(),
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
            browser::served::close();
            if let Some(board) = running.board {
                board.stop();
            }
            journal::note(&self.home, "stopped serving the web");
        }
    }

    fn updates(&self, step: &str, sessions: usize) -> String {
        let board = self.running().as_ref().and_then(|each| each.board.clone());
        board.map_or_else(
            || sessions.to_string(),
            |board| board.updates(step, sessions),
        )
    }

    fn running(&self) -> Option<String> {
        self.running().as_ref().map(|running| running.url.clone())
    }
}

#[cfg(test)]
mod tests;
