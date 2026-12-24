use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use crate::daemon::{self, Begin, Busy, Daemon, Events, Pages, Web, Working};
use crate::journal;
use crate::link::client::{probe, running, stop};

pub const DAEMON: &str = "daemon";
pub const RUN: &str = "run";
const SIGNED: [&str; 6] = [
    "GH_CONFIG_DIR",
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_PROMPT_DISABLED",
    "BROWSER",
    "GIT_CONFIG_COUNT",
];
const ADDRESS: &str = "127.0.0.1:0";
const START_WAIT: Duration = Duration::from_secs(5);
const STOP_WAIT: Duration = Duration::from_secs(30);
const IDLE: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(100);

pub fn person() -> String {
    sys::brand::variable("PERSON")
}

pub fn within() -> String {
    sys::brand::variable("WITHIN")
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
        .env_remove(within())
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
    while running(home) && start.elapsed() < STOP_WAIT {
        thread::sleep(POLL);
    }
}

fn reaped(mut child: Child) {
    thread::spawn(move || child.wait());
}

pub fn restart(home: &Path) -> Result<(), String> {
    probe(home)?;
    retire(home);
    launch(home)
}

pub fn ensure(home: &Path) -> Result<(), String> {
    match probe(home)? {
        Some(theirs) if theirs == build() => return Ok(()),
        Some(_) => retire(home),
        None => {}
    }
    launch(home)
}

pub fn revive(home: &Path) -> Result<(), String> {
    match probe(home)? {
        Some(_) => Ok(()),
        None => launch(home),
    }
}

fn impersonal(command: &mut Command) {
    command.env_remove(person());
    for name in SIGNED {
        command.env_remove(name);
    }
}

fn launch(home: &Path) -> Result<(), String> {
    let mut command = detached(home, &[DAEMON, RUN])?;
    if std::env::var_os(person()).is_some() {
        impersonal(&mut command);
    }
    let mut child = command
        .stderr(journal::open(home)?)
        .spawn()
        .map_err(|e| format!("cannot start the daemon: {e}"))?;
    let start = Instant::now();
    let mut failed = false;
    while start.elapsed() < START_WAIT && !failed {
        if running(home) {
            reaped(child);
            return Ok(());
        }
        failed = matches!(child.try_wait(), Ok(Some(status)) if !status.success());
        thread::sleep(POLL);
    }
    reaped(child);
    Err(format!(
        "the daemon did not start; see {}",
        journal::path(home).display()
    ))
}

pub struct Served {
    pub events: Events,
    pub pages: Arc<dyn Pages>,
    pub web: Arc<dyn Web>,
    pub begin: Begin,
    pub busy: Busy,
    pub working: Working,
    pub runs: Working,
}

pub fn serve(home: &Path, served: Served) -> Result<(), String> {
    daemon::run(Daemon {
        home,
        address: ADDRESS,
        built: build(),
        events: served.events,
        pages: served.pages,
        web: served.web,
        begin: served.begin,
        busy: served.busy,
        working: served.working,
        runs: served.runs,
        idle: IDLE,
    })
}

#[cfg(test)]
mod tests;
