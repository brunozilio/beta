use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

const COUNTED: &str = "GIT_CONFIG_COUNT";
const GIT: [&str; 2] = ["git", "gh"];
const CLOSED: [(&str, &str); 7] = [
    ("core.hooksPath", "/dev/null"),
    ("core.fsmonitor", "false"),
    ("core.editor", "true"),
    ("submodule.recurse", "false"),
    ("fetch.recurseSubmodules", "false"),
    ("push.recurseSubmodules", "no"),
    ("diff.submodule", "short"),
];

static SPAWNING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ran {
    pub ok: bool,
    pub out: String,
    pub err: String,
}

#[derive(Debug, Clone, Default)]
pub struct Programs {
    environment: Vec<(String, String)>,
}

pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as u64)
}

pub fn spawned(command: &mut Command) -> io::Result<Child> {
    let _alone = SPAWNING.lock().unwrap_or_else(PoisonError::into_inner);
    command.spawn()
}

fn drained(mut source: impl Read + Send + 'static) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = source.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

impl Programs {
    pub fn new(environment: Vec<(String, String)>) -> Programs {
        Programs { environment }
    }

    pub fn variable(&self, name: &str) -> Option<&str> {
        let mut named = self.environment.iter().filter(|(each, _)| each == name);
        let found = named.next_back().map(|(_, value)| value.as_str());
        found.filter(|value| !value.is_empty())
    }

    pub fn with(&self, more: Vec<(String, String)>) -> Programs {
        let mut environment = self.environment.clone();
        environment.retain(|(name, _)| !more.iter().any(|(each, _)| each == name));
        environment.extend(more);
        Programs { environment }
    }

    pub fn configured(&self, pairs: &[(String, String)]) -> Programs {
        let count = self.variable(COUNTED);
        let count: usize = count.and_then(|count| count.parse().ok()).unwrap_or(0);
        let mut more = vec![(COUNTED.to_string(), (count + pairs.len()).to_string())];
        for (at, (key, value)) in pairs.iter().enumerate() {
            let at = count + at;
            more.push((format!("GIT_CONFIG_KEY_{at}"), key.clone()));
            more.push((format!("GIT_CONFIG_VALUE_{at}"), value.clone()));
        }
        self.with(more)
    }

    fn closed(&self) -> Programs {
        let pairs = CLOSED.map(|(key, value)| (key.to_string(), value.to_string()));
        self.configured(&pairs)
    }

    pub fn finds(&self, program: &str) -> bool {
        if program.contains('/') {
            return Path::new(program).is_file();
        }
        let folders = self.variable("PATH").unwrap_or("/usr/bin:/bin").split(':');
        folders
            .map(PathBuf::from)
            .any(|folder| folder.join(program).is_file())
    }

    pub fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command.env_clear().envs(self.environment.iter().cloned());
        command
    }

    pub fn run(&self, line: &[&str], folder: &Path) -> Ran {
        self.run_with(line, folder, (None, &[]))
    }

    pub fn run_with(
        &self,
        line: &[&str],
        folder: &Path,
        (input, extra): (Option<&str>, &[(&str, &str)]),
    ) -> Ran {
        let [program, arguments @ ..] = line else {
            return Ran::default();
        };
        let failed = |err: String| Ran {
            err,
            ..Ran::default()
        };
        if !self.finds(program) {
            return failed(format!("{program} is not installed on this machine"));
        }
        let mut command = match GIT.contains(program) {
            true => self.closed().command(program),
            false => self.command(program),
        };
        command
            .args(arguments)
            .current_dir(folder)
            .env("GIT_TERMINAL_PROMPT", "0")
            .envs(extra.iter().copied())
            .stdin(input.map_or_else(Stdio::null, |_| Stdio::piped()))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = match spawned(&mut command) {
            Ok(child) => child,
            Err(error) => return failed(format!("cannot run {program}: {error}")),
        };
        let out = child.stdout.take().map(drained);
        let err = child.stderr.take().map(drained);
        if let (Some(mut stdin), Some(input)) = (child.stdin.take(), input) {
            let _ = stdin.write_all(input.as_bytes());
        }
        let ended = child.wait();
        let read = |reader: Option<thread::JoinHandle<String>>| {
            reader
                .and_then(|reader| reader.join().ok())
                .unwrap_or_default()
        };
        Ran {
            ok: ended.is_ok_and(|status| status.success()),
            out: read(out),
            err: read(err),
        }
    }
}

#[cfg(test)]
mod tests;
