mod control;
mod events;
mod idle;
mod noted;
pub mod pages;
pub mod web;

use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::files::{self, Ports};
use crate::journal;
use crate::roles::Keys;
use control::Control;
use idle::{Cause, Quiet};

pub use events::{Delivery, Events, Refused};
pub use pages::Pages;
pub use web::Web;

pub type Begin = Box<dyn FnOnce(u16) + Send>;

pub type Busy = Arc<dyn Fn() -> bool + Send + Sync>;

pub type Working = Arc<dyn Fn() -> usize + Send + Sync>;

pub struct Daemon<'a> {
    pub home: &'a Path,
    pub address: &'a str,
    pub built: u64,
    pub events: Events,
    pub pages: Arc<dyn Pages>,
    pub web: Arc<dyn Web>,
    pub begin: Begin,
    pub busy: Busy,
    pub working: Working,
    pub runs: Working,
    pub idle: Duration,
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

pub fn run(daemon: Daemon) -> Result<(), String> {
    let Some(_held) = files::hold(daemon.home)? else {
        return Ok(());
    };
    let keys = Keys::of(daemon.home)?;
    let listener = TcpListener::bind(daemon.address).map_err(|e| {
        format!(
            "cannot listen on {}: {e}. Is another daemon running?",
            daemon.address
        )
    })?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("cannot read the daemon address: {e}"))?
        .port();
    let web = daemon.web;
    let (stop, stopped) = channel();
    let quiet = Quiet::new();
    let (busy, runs) = (daemon.busy, Arc::clone(&daemon.runs));
    quiet.watch(daemon.idle, move || runs() > 0 || busy(), stop.clone());
    let control = Arc::new(Control {
        home: daemon.home.to_path_buf(),
        keys,
        stop,
        built: daemon.built,
        events: daemon.events,
        pages: daemon.pages,
        web: Arc::clone(&web),
        quiet,
        working: daemon.working,
        runs: daemon.runs,
        started: now(),
    });
    thread::spawn(move || control::listen(listener, control));
    files::write_ports(daemon.home, Ports { agent: port })?;
    journal::note(
        daemon.home,
        &format!("started {}", env!("CARGO_PKG_VERSION")),
    );
    (daemon.begin)(port);
    let cause = stopped.recv().unwrap_or(Cause::Asked);
    web.close();
    journal::note(daemon.home, cause.said());
    files::forget_ports(daemon.home);
    Ok(())
}
