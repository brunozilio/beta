use super::announced;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

const LOG: &str = "page.log";
const FORMER_PID: &str = "page.pid";
const FORMER_ADDRESS: &str = "page.address";
const RECORD: &str = "page.json";
const WAIT: Duration = Duration::from_secs(20);
const LEAVING: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(100);
const TAIL: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub pid: u32,
    pub born: String,
    pub build: u64,
    pub address: String,
    pub workspace: String,
}

pub struct Starting<'a> {
    pub plugin: &'a str,
    pub folder: &'a Path,
    pub program: &'a Path,
    pub home: &'a str,
    pub workspace: &'a str,
    pub environment: &'a [(String, String)],
}

fn asked(program: &str, arguments: &[&str]) -> Option<Output> {
    Command::new(program)
        .args(arguments)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .ok()
}

fn born(pid: u32) -> String {
    let found = asked("ps", &["-o", "lstart=", "-p", &pid.to_string()]);
    found.map_or_else(String::new, |output| {
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    })
}

pub fn build(program: &Path) -> u64 {
    let modified = program.metadata().and_then(|kept| kept.modified()).ok();
    let since = modified.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| since.as_secs())
}

pub fn works(pid: u32) -> bool {
    asked("pgrep", &["-P", &pid.to_string()]).is_some_and(|output| output.status.success())
}

pub fn forget(folder: &Path) {
    let _ = fs::remove_file(folder.join(RECORD));
}

pub fn kept(folder: &Path) -> Option<Record> {
    let value = json::parse(&fs::read_to_string(folder.join(RECORD)).ok()?).ok()?;
    let text = |key: &str| Some(value.get(key)?.as_str()?.to_string());
    let whole = |key: &str| Some(value.get(key)?.as_f64()? as u64);
    let record = Record {
        pid: u32::try_from(whole("pid")?).ok()?,
        born: text("born")?,
        build: whole("build")?,
        address: text("address")?,
        workspace: text("workspace")?,
    };
    (!record.born.is_empty() && born(record.pid) == record.born).then_some(record)
}

fn keep(folder: &Path, record: &Record) -> Result<(), String> {
    let text = |value: &str| json::Value::String(value.to_string());
    let fields = [
        ("pid", json::Value::Number(f64::from(record.pid))),
        ("born", text(&record.born)),
        ("build", json::Value::Number(record.build as f64)),
        ("address", text(&record.address)),
        ("workspace", text(&record.workspace)),
    ];
    let fields = fields.map(|(name, value)| (name.to_string(), value));
    let path = folder.join(RECORD);
    fs::write(&path, json::Value::Object(fields.to_vec()).to_json())
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn log(folder: &Path) -> Result<(File, PathBuf), String> {
    let path = folder.join(LOG);
    let refused = |error: std::io::Error| format!("cannot write {}: {error}", path.display());
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(refused)?;
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&path)
        .map_err(refused)?;
    Ok((file, path))
}

fn spawned(starting: &Starting, log: File) -> Result<Child, String> {
    let errors = log.try_clone().map_err(|error| error.to_string())?;
    let running = std::env::current_exe()
        .map_err(|error| format!("cannot find the running program: {error}"))?;
    Command::new(starting.program)
        .current_dir(starting.workspace)
        .env_clear()
        .envs(starting.environment.iter().cloned())
        .env("PAGE_NAME", sys::brand::name())
        .env("PAGE_PROGRAM", running)
        .env("PAGE_HOME", starting.home)
        .env("PAGE_WORKSPACE", starting.workspace)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(errors)
        .process_group(0)
        .spawn()
        .map_err(|error| format!("cannot start {}: {error}", starting.program.display()))
}

fn waited(starting: &Starting, log: &Path, child: &mut Child) -> Result<String, String> {
    let plugin = starting.plugin;
    let start = Instant::now();
    while start.elapsed() < WAIT {
        let said = fs::read_to_string(log).unwrap_or_default();
        if let Some(address) = announced(&said) {
            return Ok(address);
        }
        if let Ok(Some(status)) = child.try_wait() {
            let lines: Vec<&str> = said.trim().lines().collect();
            let last = lines[lines.len().saturating_sub(TAIL)..].join("\n");
            return Err(format!(
                "the web page of {plugin} stopped ({status}): {last}"
            ));
        }
        thread::sleep(POLL);
    }
    Err(format!(
        "the web page of {plugin} did not say its address within {} seconds; see {}",
        WAIT.as_secs(),
        log.display()
    ))
}

pub fn start(starting: &Starting) -> Result<Record, String> {
    let (file, path) = log(starting.folder)?;
    let mut child = spawned(starting, file)?;
    let pid = child.id();
    let told = waited(starting, &path, &mut child);
    let record = told.map(|address| Record {
        pid,
        born: born(pid),
        build: build(starting.program),
        address,
        workspace: starting.workspace.to_string(),
    });
    let done = record.and_then(|record| keep(starting.folder, &record).map(|()| record));
    if done.is_err() {
        let _ = child.kill();
    }
    thread::spawn(move || child.wait());
    done
}

pub fn retire_former(folder: &Path, program: &Path) {
    let kept = fs::read_to_string(folder.join(FORMER_PID)).unwrap_or_default();
    let pid = kept.trim();
    let ours = !pid.is_empty() && pid.chars().all(|c| c.is_ascii_digit());
    let command = || {
        let found = asked("ps", &["-o", "command=", "-p", pid]);
        found.map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let program = program.to_string_lossy();
    let lives = || command().is_some_and(|command| command.contains(program.as_ref()));
    if ours && lives() {
        let _ = asked("kill", &[pid]);
        let start = Instant::now();
        while lives() && start.elapsed() < LEAVING {
            thread::sleep(POLL);
        }
    }
    for name in [FORMER_PID, FORMER_ADDRESS] {
        let _ = fs::remove_file(folder.join(name));
    }
}

pub fn stop(folder: &Path, record: &Record) {
    let lives = || born(record.pid) == record.born;
    let pid = record.pid.to_string();
    for signal in ["-TERM", "-KILL"] {
        if lives() {
            let _ = asked("kill", &[signal, &pid]);
        }
        let start = Instant::now();
        while lives() && start.elapsed() < LEAVING {
            thread::sleep(POLL);
        }
    }
    forget(folder);
}
