mod agents;
mod phones;
mod router;

use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread;

use crate::files::{self, Ports};
use agents::Agents;
use router::Router;

pub type Launch = Arc<dyn Fn(&str, &str) -> Result<(), String> + Send + Sync>;

pub struct Daemon<'a> {
    pub home: &'a Path,
    pub phone_address: &'a str,
    pub agent_address: &'a str,
    pub computer: &'a str,
    pub launch: Launch,
}

const PHONE_WORKERS: usize = 4;

pub fn run(daemon: Daemon) -> Result<(), String> {
    let key = files::key(daemon.home)?;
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
    let handler = phones::handler(router.clone(), key.clone(), daemon.launch);
    let server = httpd::serve(daemon.phone_address, PHONE_WORKERS, handler)?;
    let (stop, stopped) = channel();
    let agents = Arc::new(Agents {
        router: router.clone(),
        key,
        stop,
    });
    thread::spawn(move || agents::listen(listener, agents));
    files::write_ports(
        daemon.home,
        Ports {
            phone: server.port,
            agent: agent_port,
        },
    )?;
    let _ = stopped.recv();
    files::forget_ports(daemon.home);
    router.stop();
    server.stop();
    Ok(())
}
