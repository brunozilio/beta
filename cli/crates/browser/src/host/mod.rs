mod guard;
mod knock;
pub(crate) mod proof;
mod relay;
mod remote;
pub(crate) mod serve;
mod wire;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use httpd::Server;

use crate::extension::{self, PORT};
use crate::home::{self, Home};
use crate::hub::Hub;
pub use relay::relay;
pub use remote::Link;
use serve::handler;

const WORKERS: usize = 8;
const RPC: &str = "/api/browser/hub";

struct Hosted {
    hub: Hub,
    _server: Server,
}

type AllHosted = BTreeMap<PathBuf, Hosted>;

static HOSTED: Mutex<AllHosted> = Mutex::new(BTreeMap::new());

fn hosted() -> MutexGuard<'static, AllHosted> {
    HOSTED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn link() -> Result<Link, String> {
    let home = home::here()?;
    if !home.is_lent() {
        return host(&home);
    }
    Ok(match home.port() {
        Some(port) => Link::Remote {
            port,
            key: Arc::new(home.secret()?),
        },
        None => Link::Local(Hub::default()),
    })
}

pub fn host(home: &Home) -> Result<Link, String> {
    let mut hosted = hosted();
    if let Some(found) = hosted.get(home.path()) {
        return Ok(Link::Local(found.hub.clone()));
    }
    let key = home.secret()?;
    let hub = Hub::default();
    let port = match home.is_lent() {
        true => 0,
        false => {
            hub.expect(&extension::install(&home.extension(), PORT, &key)?.build);
            PORT
        }
    };
    let handler = handler(hub.clone(), key.clone(), home.clone());
    let server = match httpd::serve(&format!("127.0.0.1:{port}"), WORKERS, handler) {
        Ok(server) => server,
        Err(problem) if home.is_lent() => return Err(problem),
        Err(_) => {
            let key = Arc::new(key);
            return Ok(Link::Remote { port, key });
        }
    };
    if home.is_lent() {
        home.keep_port(server.port)?;
    }
    let kept = Hosted {
        hub: hub.clone(),
        _server: server,
    };
    hosted.insert(home.path().to_path_buf(), kept);
    Ok(Link::Local(hub))
}

pub fn drop_every_browser() {
    hosted().values().for_each(|each| each.hub.drop_all());
}

static OFFERED: AtomicBool = AtomicBool::new(false);

pub fn start() {
    if !crate::home::here().is_ok_and(|home| home.enabled()) {
        return;
    }
    OFFERED.store(true, Ordering::SeqCst);
    let _ = link();
}

pub fn offered() -> bool {
    OFFERED.load(Ordering::SeqCst)
}
