use crate::shell::kill_group;
use sdk::ports::{self, Alive, Launch, Ready, Started};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

const TAIL: u64 = 16 * 1024;
const POLL: Duration = Duration::from_millis(100);
const PROBE_EVERY: Duration = Duration::from_millis(250);

pub struct Process {
    logs: PathBuf,
    children: Mutex<HashMap<String, Entry>>,
}

struct Entry {
    child: Child,
    port: Option<u16>,
    used: Instant,
    idle: Option<Duration>,
    ready: bool,
}

impl Entry {
    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn kill(&mut self) {
        kill_group(&mut self.child);
        let _ = self.child.wait();
    }

    fn expired(&self) -> bool {
        self.ready && self.idle.is_some_and(|idle| self.used.elapsed() >= idle)
    }
}

impl Process {
    pub fn new(logs: PathBuf) -> Self {
        Process {
            logs,
            children: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, HashMap<String, Entry>>, String> {
        self.children
            .lock()
            .map_err(|_| "the process table broke; restart the program".to_string())
    }

    fn log_path(&self, key: &str) -> PathBuf {
        let name: String = key
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || "._-".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.logs.join(format!("{name}.log"))
    }

    fn open_log(&self, key: &str) -> Result<File, String> {
        fs::create_dir_all(&self.logs)
            .and_then(|()| fs::set_permissions(&self.logs, fs::Permissions::from_mode(0o700)))
            .map_err(|error| {
                format!("could not prepare the log folder: {error}; check the data folder")
            })?;
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(self.log_path(key))
            .map_err(|error| {
                format!("could not open the log of {key}: {error}; check the data folder")
            })
    }

    fn tail(&self, key: &str) -> String {
        tail_of(&self.log_path(key)).unwrap_or_default()
    }

    fn reap(map: &mut HashMap<String, Entry>) {
        let gone: Vec<String> = map
            .iter_mut()
            .filter_map(|(key, entry)| (!entry.alive() || entry.expired()).then(|| key.clone()))
            .collect();
        for key in gone {
            if let Some(mut entry) = map.remove(&key) {
                entry.kill();
            }
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if let Ok(mut map) = self.children.lock() {
            map.values_mut().for_each(Entry::kill);
        }
    }
}

fn tail_of(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(TAIL)))
        .ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn free_port() -> Result<u16, String> {
    TcpListener::bind(("127.0.0.1", 0))
        .and_then(|socket| socket.local_addr())
        .map(|address| address.port())
        .map_err(|error| format!("no free local port: {error}; close some programs and retry"))
}

fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

fn probe(port: u16, path: &str) -> bool {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_secs(1)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let request = format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n");
    let mut line = [0u8; 12];
    stream.write_all(request.as_bytes()).is_ok()
        && stream.read_exact(&mut line).is_ok()
        && line.starts_with(b"HTTP/1.")
        && line[9] == b'2'
}

fn check(launch: &Launch) -> Result<(), String> {
    if launch.key.is_empty() || launch.key.chars().any(char::is_control) {
        return Err(
            "the process key is empty or has control characters; give it a plain name".to_string(),
        );
    }
    if launch.command.is_empty() || launch.command.contains('\0') {
        return Err("the command is empty; give the program to run".to_string());
    }
    match &launch.ready {
        Some(Ready { http, .. }) if !launch.port => {
            Err(format!("ready check {http} needs a port; set port to true"))
        }
        Some(Ready { http, .. })
            if !http.starts_with('/')
                || http.chars().any(|c| c.is_control() || c.is_whitespace()) =>
        {
            Err("the ready path must start with / and have no spaces".to_string())
        }
        _ => Ok(()),
    }
}

impl Process {
    fn spawn(&self, launch: &Launch, port: Option<u16>) -> Result<Child, String> {
        let log = self.open_log(&launch.key)?;
        let copy = log.try_clone().map_err(|error| {
            format!(
                "could not open the log of {}: {error}; try again",
                launch.key
            )
        })?;
        let shown = port.map_or(String::new(), |port| port.to_string());
        let args = launch.args.iter().map(|arg| arg.replace("{port}", &shown));
        Command::new(&launch.command)
            .args(args)
            .envs(launch.env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(copy)
            .process_group(0)
            .spawn()
            .map_err(|error| {
                format!(
                    "could not start {}: {error}; check that the program exists and can run",
                    launch.command
                )
            })
    }

    fn running(&self, key: &str) -> Result<Option<Started>, String> {
        let mut map = self.lock()?;
        Self::reap(&mut map);
        Ok(map.get_mut(key).map(|entry| {
            entry.used = Instant::now();
            Started {
                started: false,
                port: entry.port.filter(|_| entry.ready),
            }
        }))
    }

    fn launch(&self, launch: &Launch) -> Result<Option<u16>, String> {
        let port = if launch.port {
            Some(free_port()?)
        } else {
            None
        };
        let child = self.spawn(launch, port)?;
        let entry = Entry {
            child,
            port,
            used: Instant::now(),
            idle: launch.idle_seconds.map(Duration::from_secs),
            ready: launch.ready.is_none(),
        };
        self.lock()?.insert(launch.key.clone(), entry);
        Ok(port)
    }

    fn drop_entry(&self, key: &str) {
        if let Ok(mut map) = self.lock()
            && let Some(mut entry) = map.remove(key)
        {
            entry.kill();
        }
    }

    fn alive(&self, key: &str) -> bool {
        self.lock()
            .is_ok_and(|mut map| map.get_mut(key).is_some_and(Entry::alive))
    }

    fn await_ready(&self, key: &str, port: u16, ready: &Ready) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(ready.seconds);
        loop {
            if !self.alive(key) {
                let output = self.tail(key);
                self.drop_entry(key);
                return Err(format!(
                    "{key} stopped before it was ready; its output was: {output}"
                ));
            }
            if probe(port, &ready.http) {
                if let Some(entry) = self.lock()?.get_mut(key) {
                    entry.ready = true;
                }
                return Ok(());
            }
            if Instant::now() >= deadline {
                let output = self.tail(key);
                self.drop_entry(key);
                return Err(format!(
                    "{key} was not ready after {} seconds; raise the wait or check its output: {output}",
                    ready.seconds
                ));
            }
            thread::sleep(PROBE_EVERY);
        }
    }
}

impl ports::Process for Process {
    fn which(&self, command: &str) -> Option<String> {
        if command.is_empty() || command.contains('\0') {
            return None;
        }
        if command.contains('/') {
            return executable(Path::new(command)).then(|| command.to_string());
        }
        let paths = std::env::var_os("PATH")?;
        std::env::split_paths(&paths)
            .map(|folder| folder.join(command))
            .find(|path| executable(path))
            .map(|path| path.to_string_lossy().into_owned())
    }

    fn start(&self, launch: &Launch) -> Result<Started, String> {
        check(launch)?;
        if let Some(known) = self.running(&launch.key)? {
            return Ok(known);
        }
        let port = self.launch(launch)?;
        if let (Some(ready), Some(port)) = (&launch.ready, port) {
            self.await_ready(&launch.key, port, ready)?;
        }
        Ok(Started {
            started: true,
            port,
        })
    }

    fn status(&self, key: &str) -> Result<String, String> {
        let mut map = self.lock()?;
        Self::reap(&mut map);
        Ok(match map.get(key) {
            None => "absent",
            Some(entry) if entry.ready => "running",
            Some(_) => "starting",
        }
        .to_string())
    }

    fn stop(&self, key: &str, unused_ms: Option<u64>, wait_ms: u64) -> Result<bool, String> {
        let deadline = Instant::now() + Duration::from_millis(wait_ms);
        loop {
            let mut map = self.lock()?;
            Self::reap(&mut map);
            let Some(entry) = map.get_mut(key) else {
                return Ok(true);
            };
            let idle = entry.used.elapsed();
            if unused_ms.is_none_or(|unused| idle >= Duration::from_millis(unused)) {
                entry.kill();
                map.remove(key);
                return Ok(true);
            }
            drop(map);
            if Instant::now() >= deadline {
                return Ok(false);
            }
            thread::sleep(POLL.min(deadline.saturating_duration_since(Instant::now())));
        }
    }

    fn list(&self) -> Result<Vec<Alive>, String> {
        let mut map = self.lock()?;
        Self::reap(&mut map);
        let mut alive: Vec<Alive> = map
            .iter()
            .map(|(key, entry)| Alive {
                key: key.clone(),
                state: if entry.ready { "running" } else { "starting" }.to_string(),
                busy: false,
                unused_ms: entry.used.elapsed().as_millis() as u64,
                port: entry.port,
            })
            .collect();
        alive.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(alive)
    }

    fn output(&self, key: &str) -> Result<String, String> {
        tail_of(&self.log_path(key))
            .ok_or_else(|| format!("{key} has no output yet; start it first"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    use ports::Process as _;

    fn sh(key: &str, script: &str) -> Launch {
        Launch {
            key: key.to_string(),
            command: "sh".to_string(),
            args: vec!["-c".to_string(), script.to_string(), "{port}".to_string()],
            ..Launch::default()
        }
    }

    fn process(name: &str) -> (Folder, Process) {
        let folder = Folder::new(name);
        let process = Process::new(PathBuf::from(folder.join("logs")));
        (folder, process)
    }

    #[test]
    fn a_started_command_runs_with_its_port_listed_and_stops_on_request() {
        let (_folder, process) = process("process-run");
        let launch = Launch {
            port: true,
            ..sh("a", "echo port=$0; exec sleep 30")
        };
        let started = process.start(&launch).unwrap();
        let port = started.port.unwrap();
        assert!(started.started);
        assert_eq!(process.status("a").unwrap(), "running");
        assert_eq!(process.list().unwrap()[0].port, Some(port));
        thread::sleep(Duration::from_millis(300));
        assert!(
            process
                .output("a")
                .unwrap()
                .contains(&format!("port={port}"))
        );
        assert!(process.stop("a", None, 0).unwrap());
        assert_eq!(process.status("a").unwrap(), "absent");
        assert!(process.stop("a", None, 0).unwrap());
    }

    #[test]
    fn starting_a_running_key_again_reuses_it() {
        let (_folder, process) = process("process-again");
        let launch = Launch {
            port: true,
            ..sh("a", "exec sleep 30")
        };
        let first = process.start(&launch).unwrap();
        let second = process.start(&launch).unwrap();
        assert!(!second.started);
        assert_eq!(first.port, second.port);
        assert_eq!(process.list().unwrap().len(), 1);
    }

    #[test]
    fn a_command_that_exits_is_forgotten_and_can_start_again() {
        let (_folder, process) = process("process-exit");
        process.start(&sh("a", "exit 0")).unwrap();
        thread::sleep(Duration::from_millis(300));
        assert_eq!(process.status("a").unwrap(), "absent");
        assert!(process.start(&sh("a", "exit 0")).unwrap().started);
    }

    #[test]
    fn stop_waits_for_the_key_to_be_unused_for_long_enough() {
        let (_folder, process) = process("process-unused");
        process.start(&sh("a", "exec sleep 30")).unwrap();
        assert!(!process.stop("a", Some(60_000), 0).unwrap());
        assert!(!process.stop("a", Some(60_000), 200).unwrap());
        assert!(process.stop("a", Some(150), 3000).unwrap());
        assert_eq!(process.status("a").unwrap(), "absent");
    }

    #[test]
    fn an_idle_process_is_stopped_after_its_idle_seconds() {
        let (_folder, process) = process("process-idle");
        let launch = Launch {
            idle_seconds: Some(1),
            ..sh("a", "exec sleep 30")
        };
        process.start(&launch).unwrap();
        assert_eq!(process.status("a").unwrap(), "running");
        thread::sleep(Duration::from_millis(1300));
        assert_eq!(process.status("a").unwrap(), "absent");
    }

    #[test]
    fn a_process_that_never_gets_ready_fails_with_its_output_and_is_removed() {
        let (_folder, process) = process("process-never");
        let launch = Launch {
            port: true,
            ready: Some(Ready {
                http: "/health".to_string(),
                seconds: 1,
            }),
            ..sh("a", "echo loading; exec sleep 30")
        };
        let error = process.start(&launch).unwrap_err();
        assert!(error.contains("not ready after 1 seconds") && error.contains("loading"));
        assert_eq!(process.status("a").unwrap(), "absent");
    }

    #[test]
    fn a_process_that_dies_while_loading_fails_at_once() {
        let (_folder, process) = process("process-dies");
        let launch = Launch {
            port: true,
            ready: Some(Ready {
                http: "/".to_string(),
                seconds: 30,
            }),
            ..sh("a", "echo boom; exit 3")
        };
        let started = Instant::now();
        let error = process.start(&launch).unwrap_err();
        assert!(error.contains("stopped before it was ready") && error.contains("boom"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_server_that_answers_the_ready_path_is_reported_ready() {
        let (_folder, process) = process("process-ready");
        let Some(python) = process.which("python3") else {
            return;
        };
        let launch = Launch {
            command: python,
            args: ["-m", "http.server", "{port}", "--bind", "127.0.0.1"]
                .map(String::from)
                .to_vec(),
            port: true,
            ready: Some(Ready {
                http: "/".to_string(),
                seconds: 20,
            }),
            ..Launch::default()
        };
        let launch = Launch {
            key: "web".to_string(),
            ..launch
        };
        let started = process.start(&launch).unwrap();
        assert!(probe(started.port.unwrap(), "/"));
        assert!(process.stop("web", None, 0).unwrap());
    }

    #[test]
    fn which_finds_programs_on_the_path_and_refuses_the_rest() {
        let (_folder, process) = process("process-which");
        assert!(
            process
                .which("sh")
                .is_some_and(|path| path.ends_with("/sh"))
        );
        assert_eq!(process.which("no-such-program-here"), None);
        assert_eq!(process.which(""), None);
        assert_eq!(process.which("/bin/sh"), Some("/bin/sh".to_string()));
    }

    #[test]
    fn bad_launches_are_refused_before_anything_runs() {
        let (_folder, process) = process("process-bad");
        assert!(process.start(&sh("", "true")).is_err());
        let no_port = Launch {
            ready: Some(Ready {
                http: "/".to_string(),
                seconds: 1,
            }),
            ..sh("a", "true")
        };
        assert!(
            process
                .start(&no_port)
                .unwrap_err()
                .contains("needs a port")
        );
        let missing = Launch {
            command: "/no/such/program".to_string(),
            ..sh("b", "true")
        };
        assert!(process.start(&missing).is_err());
    }
}
