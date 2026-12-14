mod guard;
mod knock;
pub(crate) mod proof;
mod remote;
mod serve;
mod wire;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use httpd::Server;

use crate::extension::{self, PORT};
use crate::hub::Hub;
pub use remote::Link;
use serve::handler;

const WORKERS: usize = 8;
const RPC: &str = "/api/browser/hub";

struct Hosted {
    hub: Hub,
    _server: Server,
}

static HOSTED: OnceLock<Hosted> = OnceLock::new();
static STARTING: Mutex<()> = Mutex::new(());

pub fn link() -> Result<Link, String> {
    if let Some(hosted) = HOSTED.get() {
        return Ok(Link::Local(hosted.hub.clone()));
    }
    let _guard = STARTING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(hosted) = HOSTED.get() {
        return Ok(Link::Local(hosted.hub.clone()));
    }
    let key = extension::secret()?;
    let hub = Hub::default();
    let installed = extension::install(&extension::folder()?, PORT, &key)?;
    hub.expect(&installed.build);
    match httpd::serve(
        &format!("127.0.0.1:{PORT}"),
        WORKERS,
        handler(hub.clone(), key.clone()),
    ) {
        Ok(server) => {
            let _ = HOSTED.set(Hosted {
                hub: hub.clone(),
                _server: server,
            });
            Ok(Link::Local(hub))
        }
        Err(_) => Ok(Link::Remote {
            port: PORT,
            key: Arc::new(key),
        }),
    }
}

static OFFERED: AtomicBool = AtomicBool::new(false);

pub fn start() {
    OFFERED.store(true, Ordering::SeqCst);
    let _ = link();
}

pub fn offered() -> bool {
    OFFERED.load(Ordering::SeqCst)
}
