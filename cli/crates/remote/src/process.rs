use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use crate::daemon::{self, Begin, Busy, Daemon, Events, Gateway, Launch, Pages, Start};
use crate::journal;
use crate::link::client::{built, running, stop};

pub const DAEMON: &str = "daemon";
pub const RUN: &str = "run";
pub const FORMER_DAEMON: &str = "remote-daemon";
pub const SESSION: &str = "remote-session";
const AGENT_ADDRESS: &str = "127.0.0.1:0";
const START_WAIT: Duration = Duration::from_secs(5);
const IDLE: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(100);

pub fn ticket() -> String {
    sys::brand::variable("REMOTE_TICKET")
}

pub fn resume() -> String {
    sys::brand::variable("REMOTE_RESUME")
}

pub fn prompt() -> String {
    sys::brand::variable("REMOTE_PROMPT")
}

pub fn home_variable() -> String {
    sys::brand::variable("HOME")
}

fn program() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("cannot find the running program: {e}"))
}

fn detached(home: &Path, arguments: &[&str]) -> Result<Command, String> {
    let mut command = Command::new(program()?);
    command
        .args(arguments)
        .env(home_variable(), home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    Ok(command)
}

pub fn build() -> u64 {
    let modified = program()
        .ok()
        .and_then(|path| path.metadata().ok()?.modified().ok());
    let since = modified.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| since.as_secs())
}

fn retire(home: &Path) {
    let _ = stop(home);
    let start = Instant::now();
    while running(home) && start.elapsed() < START_WAIT {
        thread::sleep(POLL);
    }
}

fn reaped(mut child: Child) {
    thread::spawn(move || child.wait());
}

pub fn restart(home: &Path) -> Result<(), String> {
    retire(home);
    launch(home)
}

pub fn ensure(home: &Path) -> Result<(), String> {
    match built(home) {
        Some(theirs) if theirs == build() => return Ok(()),
        Some(_) => retire(home),
        None => {}
    }
    launch(home)
}

pub fn revive(home: &Path) -> Result<(), String> {
    if running(home) {
        return Ok(());
    }
    launch(home)
}

fn launch(home: &Path) -> Result<(), String> {
    let child = detached(home, &[DAEMON, RUN])?
        .stderr(journal::open(home)?)
        .spawn()
        .map_err(|e| format!("cannot start the daemon: {e}"))?;
    reaped(child);
    let start = Instant::now();
    while start.elapsed() < START_WAIT {
        if running(home) {
            return Ok(());
        }
        thread::sleep(POLL);
    }
    Err(format!(
        "the daemon did not start; see {}",
        journal::path(home).display()
    ))
}

pub fn session(home: &Path, workspace: &str, environment: &[(&str, &str)]) -> Result<(), String> {
    session_with(home, workspace, &[], environment)
}

fn session_with(
    home: &Path,
    workspace: &str,
    carried: &[(String, String)],
    environment: &[(&str, &str)],
) -> Result<(), String> {
    let mut command = detached(home, &[SESSION])?;
    if !carried.is_empty() {
        command
            .env_clear()
            .envs(carried.iter().cloned())
            .env(home_variable(), home);
    }
    command
        .current_dir(workspace)
        .envs(environment.iter().copied());
    command
        .spawn()
        .map(reaped)
        .map_err(|e| format!("cannot start a session in {workspace}: {e}"))
}

fn launcher(home: &Path) -> Launch {
    let home = home.to_path_buf();
    Arc::new(move |start: &Start| {
        let (ticket, resume, prompt) = (ticket(), resume(), prompt());
        let mut environment = vec![(ticket.as_str(), start.ticket.as_str())];
        if !start.resume.is_empty() {
            environment.push((resume.as_str(), start.resume.as_str()));
        }
        if !start.prompt.is_empty() {
            environment.push((prompt.as_str(), start.prompt.as_str()));
        }
        session_with(&home, &start.workspace, &start.environment, &environment)
    })
}

pub struct Served {
    pub gateway: Gateway,
    pub events: Events,
    pub pages: Arc<dyn Pages>,
    pub begin: Begin,
    pub busy: Busy,
}

pub fn serve(home: &Path, served: Served) -> Result<(), String> {
    daemon::run(Daemon {
        home,
        agent_address: AGENT_ADDRESS,
        computer: &crate::address::computer(),
        launch: launcher(home),
        built: build(),
        gateway: served.gateway,
        events: served.events,
        pages: served.pages,
        begin: served.begin,
        busy: served.busy,
        idle: IDLE,
    })
}
