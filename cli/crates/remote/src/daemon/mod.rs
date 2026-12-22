mod agents;
mod events;
mod gate;
mod idle;
mod noted;
pub mod pages;
mod router;
pub mod team;
mod watched;
pub mod web;

use std::net::TcpListener;
use std::path::Path;
use std::process::Child;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use access::Identity;

use crate::files::{self, Ports};
use crate::journal;
use crate::roles::Keys;
use agents::Agents;
use gate::{Gate, Opening};
use idle::{Cause, Quiet};
use router::{Router, now};

pub use events::{Delivery, Events, Refused};
pub use pages::Pages;
pub use router::Start;
pub use team::Team;
pub use web::Web;

pub type Launch = Arc<dyn Fn(&Start) -> Result<Option<Child>, String> + Send + Sync>;

pub type Gateway = Arc<dyn Fn(Option<u16>) -> Result<u16, String> + Send + Sync>;

pub type Begin = Box<dyn FnOnce(u16) + Send>;

pub type Busy = Arc<dyn Fn() -> bool + Send + Sync>;

pub type Working = Arc<dyn Fn() -> usize + Send + Sync>;

pub struct Daemon<'a> {
    pub home: &'a Path,
    pub agent_address: &'a str,
    pub computer: &'a str,
    pub identity: Arc<dyn Identity>,
    pub team: Team,
    pub launch: Launch,
    pub built: u64,
    pub gateway: Gateway,
    pub events: Events,
    pub pages: Arc<dyn Pages>,
    pub web: Arc<dyn Web>,
    pub begin: Begin,
    pub busy: Busy,
    pub working: Working,
    pub idle: Duration,
}

pub fn run(daemon: Daemon) -> Result<(), String> {
    let Some(_held) = files::hold(daemon.home)? else {
        return Ok(());
    };
    let keys = Keys::of(daemon.home)?;
    let router = Router::new(daemon.home, daemon.computer).shared_by(daemon.team);
    let listener = TcpListener::bind(daemon.agent_address).map_err(|e| {
        format!(
            "cannot listen on {}: {e}. Is another daemon running?",
            daemon.agent_address
        )
    })?;
    let agent_port = listener
        .local_addr()
        .map_err(|e| format!("cannot read the daemon address: {e}"))?
        .port();
    let gate = Gate::new(Opening {
        home: daemon.home.to_path_buf(),
        agent: agent_port,
        router: router.clone(),
        gateway: daemon.gateway,
    });
    let web = daemon.web;
    let (stop, stopped) = channel();
    let quiet = Quiet::new();
    quiet.watch(
        daemon.idle,
        working(&router, &gate, daemon.busy),
        stop.clone(),
    );
    let agents = Arc::new(Agents {
        router: router.clone(),
        home: daemon.home.to_path_buf(),
        keys,
        identity: daemon.identity,
        stop,
        gate: gate.clone(),
        launch: daemon.launch,
        built: daemon.built,
        events: daemon.events,
        pages: daemon.pages,
        web: Arc::clone(&web),
        quiet,
        working: daemon.working,
        started: now(),
    });
    thread::spawn(move || agents::listen(listener, agents));
    let ports = Ports {
        phone: 0,
        agent: agent_port,
    };
    files::write_ports(daemon.home, ports)?;
    journal::note(
        daemon.home,
        &format!("started {}", env!("CARGO_PKG_VERSION")),
    );
    (daemon.begin)(agent_port);
    let cause = stopped.recv().unwrap_or(Cause::Asked);
    web.close();
    ended(daemon.home, cause, (&gate, &router))
}

fn ended(home: &Path, cause: Cause, (gate, router): (&Gate, &Router)) -> Result<(), String> {
    journal::note(home, cause.said());
    let _ = gate.close();
    files::forget_ports(home);
    router.stop();
    Ok(())
}

fn working(router: &Router, gate: &Gate, busy: Busy) -> impl Fn() -> bool + Send + use<> {
    let (router, gate) = (router.clone(), gate.clone());
    move || router.linked() || gate.opened() != 0 || busy()
}
