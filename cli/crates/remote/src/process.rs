use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use access::{Identity, Principal};

use crate::daemon::{
    self, Begin, Busy, Daemon, Events, Gateway, Launch, Pages, Start, Team, Web, Working,
};
use crate::journal;
use crate::link::client::{probe, running, stop};

pub const DAEMON: &str = "daemon";
pub const RUN: &str = "run";
pub const FORMER_DAEMON: &str = "remote-daemon";
pub const SESSION: &str = "remote-session";
const SIGNED: [&str; 6] = [
    "GH_CONFIG_DIR",
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_PROMPT_DISABLED",
    "BROWSER",
    "GIT_CONFIG_COUNT",
];
const AGENT_ADDRESS: &str = "127.0.0.1:0";
const START_WAIT: Duration = Duration::from_secs(5);
const STOP_WAIT: Duration = Duration::from_secs(30);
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

pub fn by() -> String {
    sys::brand::variable("REMOTE_BY")
}

pub fn person() -> String {
    sys::brand::variable("PERSON")
}

pub fn within() -> String {
    sys::brand::variable("WITHIN")
}

pub fn held() -> String {
    sys::brand::variable("REMOTE_HELD")
}

pub fn watched() -> String {
    sys::brand::variable("WATCH_RUN")
}

fn own() -> [String; 7] {
    [
        ticket(),
        resume(),
        prompt(),
        held(),
        by(),
        within(),
        watched(),
    ]
}

pub fn home_variable() -> String {
    sys::brand::variable("HOME")
}

pub type Lends = Arc<dyn Fn(&Principal) -> Result<Vec<(String, String)>, String> + Send + Sync>;

fn program() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("cannot find the running program: {e}"))
}

fn detached(home: &Path, arguments: &[&str]) -> Result<Command, String> {
    let mut command = Command::new(program()?);
    for name in own() {
        command.env_remove(name);
    }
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
    if probe(home)?.is_some() {
        return Ok(());
    }
    launch(home)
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

pub fn session(home: &Path, workspace: &str, environment: &[(&str, &str)]) -> Result<(), String> {
    let command = session_with(home, workspace, &[], environment)?;
    started(command, workspace).map(reaped)
}

fn started(mut command: Command, workspace: &str) -> Result<Child, String> {
    command
        .spawn()
        .map_err(|e| format!("cannot start a session in {workspace}: {e}"))
}

fn session_with(
    home: &Path,
    workspace: &str,
    carried: &[(String, String)],
    environment: &[(&str, &str)],
) -> Result<Command, String> {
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
    Ok(command)
}

fn launcher(home: &Path, lends: Lends) -> Launch {
    let home = home.to_path_buf();
    Arc::new(move |start: &Start| {
        let who = start.by.value().to_json();
        let given = [
            (by(), who.as_str()),
            (ticket(), start.ticket.as_str()),
            (resume(), start.resume.as_str()),
            (prompt(), start.prompt.as_str()),
            (held(), if start.held { "1" } else { "" }),
        ];
        let given: Vec<(&str, &str)> = given
            .iter()
            .filter(|(_, value)| !value.is_empty())
            .map(|(name, value)| (name.as_str(), *value))
            .collect();
        let mut command = session_with(&home, &start.workspace, &start.environment, &given)?;
        command.envs(lends(&start.by.who)?).stderr(Stdio::piped());
        started(command, &start.workspace).map(Some)
    })
}

pub struct Served {
    pub gateway: Gateway,
    pub events: Events,
    pub identity: Arc<dyn Identity>,
    pub team: Team,
    pub pages: Arc<dyn Pages>,
    pub web: Arc<dyn Web>,
    pub begin: Begin,
    pub busy: Busy,
    pub working: Working,
    pub lends: Lends,
}

pub fn serve(home: &Path, served: Served) -> Result<(), String> {
    daemon::run(Daemon {
        home,
        agent_address: AGENT_ADDRESS,
        computer: &crate::address::computer(),
        identity: served.identity,
        team: served.team,
        launch: launcher(home, served.lends),
        built: build(),
        gateway: served.gateway,
        events: served.events,
        pages: served.pages,
        web: served.web,
        begin: served.begin,
        busy: served.busy,
        working: served.working,
        idle: IDLE,
    })
}

#[cfg(test)]
mod tests;
