mod agents;
mod events;
mod gate;
mod router;

use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread;

use crate::files::{self, Ports};
use crate::roles::Keys;
use agents::Agents;
use gate::{Gate, Opening};
use router::Router;

pub use events::{Delivery, Events, Refused};
pub use router::Start;

pub type Launch = Arc<dyn Fn(&Start) -> Result<(), String> + Send + Sync>;

pub type Gateway = Arc<dyn Fn(Option<u16>) -> Result<u16, String> + Send + Sync>;

pub struct Daemon<'a> {
    pub home: &'a Path,
    pub agent_address: &'a str,
    pub computer: &'a str,
    pub launch: Launch,
    pub built: u64,
    pub gateway: Gateway,
    pub events: Events,
}

pub fn run(daemon: Daemon) -> Result<(), String> {
    let keys = Keys::of(daemon.home)?;
    let router = Router::new(daemon.home, daemon.computer);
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
    let (stop, stopped) = channel();
    let agents = Arc::new(Agents {
        router: router.clone(),
        keys,
        stop,
        gate: gate.clone(),
        launch: daemon.launch,
        built: daemon.built,
        events: daemon.events,
    });
    thread::spawn(move || agents::listen(listener, agents));
    files::write_ports(
        daemon.home,
        Ports {
            phone: 0,
            agent: agent_port,
        },
    )?;
    let _ = stopped.recv();
    let _ = gate.close();
    files::forget_ports(daemon.home);
    router.stop();
    Ok(())
}
