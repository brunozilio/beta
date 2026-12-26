use std::fs;
use std::os::unix::fs::MetadataExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

mod away;
mod ending;
mod entering;
mod identity;
mod linked;
mod mounts;
pub mod network;
mod places;
mod posture;
mod shared;

use crate::gauges::label;
pub use away::Away;
pub use ending::{Beyond, Single};
pub use entering::inside;
pub use identity::{groups, people};
use network::{Block, Network};
use places::{HOME, complained, drain, under, unique};
pub use posture::Posture;
pub(crate) use posture::Postures;
use shared::{LAY, VARIABLE};

pub const PROCESSES: &str = "1024";
const READY: Duration = Duration::from_secs(600);
const POLL: Duration = Duration::from_millis(100);
const END: &str = "n=0; while [ ! -s \"/tmp/.run-$0\" ] && [ $n -lt 40 ]; do sleep 0.05; n=$((n+1)); done; kill -s KILL -- \"-$(cat \"/tmp/.run-$0\")\" 2>/dev/null; rm -f \"/tmp/.run-$0\"";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub runtime: String,
    pub image: String,
    pub network: Network,
    pub memory: String,
    pub cpus: String,
    pub mounts: Vec<String>,
    pub variables: Vec<(String, String)>,
}

pub(crate) struct Housed {
    pub(crate) runtime: String,
    pub(crate) container: String,
    pub(crate) user: (u32, u32),
}

struct Running {
    name: String,
    child: Child,
    _open: Option<ChildStdin>,
}

type Held = Arc<Mutex<Option<Running>>>;

#[derive(Clone)]
pub struct Sandbox {
    settings: Settings,
    root: String,
    hidden: Vec<String>,
    block: Block,
    posture: Posture,
    away: Option<Away>,
    running: Held,
    beside: Option<Held>,
    runs: Arc<AtomicU64>,
}

impl Sandbox {
    pub fn new(settings: Settings, root: &str) -> Sandbox {
        Sandbox {
            settings,
            root: root.to_string(),
            hidden: Vec::new(),
            block: Block::default(),
            posture: Posture::Open,
            away: None,
            running: Arc::default(),
            beside: None,
            runs: Arc::default(),
        }
    }

    pub fn hiding(mut self, folder: &str) -> Sandbox {
        self.hidden.push(folder.to_string());
        self
    }

    fn confined(&self) -> Result<Vec<String>, String> {
        let owner = fs::metadata(&self.root)
            .map_err(|error| format!("cannot read {}: {error}", self.root))?;
        let mut arguments: Vec<String> = [
            "--rm",
            "--init",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--pids-limit",
            PROCESSES,
        ]
        .map(str::to_string)
        .to_vec();
        let mut given = |name: &str, value: String| {
            arguments.push(name.to_string());
            arguments.push(value);
        };
        let task = std::env::var(toolbox::tasks::variable()).unwrap_or_default();
        if !task.is_empty() {
            given("--label", format!("{}={task}", label()));
        }
        given("--user", format!("{}:{}", owner.uid(), owner.gid()));
        if self.settings.runtime.ends_with("podman") {
            given("--userns", "keep-id".to_string());
        }
        if let Some(network) = self.network()? {
            given("--network", network);
        }
        for (name, value) in [
            ("--memory", &self.settings.memory),
            ("--cpus", &self.settings.cpus),
        ] {
            if !value.is_empty() {
                given(name, value.clone());
            }
        }
        let (mounts, shared) = self.mounted()?;
        let mounts = mounts
            .into_iter()
            .chain(self.identified((owner.uid(), owner.gid())));
        for mount in mounts {
            given("--mount", mount);
        }
        given("-e", format!("{VARIABLE}={shared}"));
        given("-e", format!("HOME={HOME}"));
        for (name, _) in &self.settings.variables {
            given("-e", name.clone());
        }
        given("-w", self.root.clone());
        Ok(arguments)
    }

    fn started(&self) -> Result<Running, String> {
        let runtime = &self.settings.runtime;
        let name = format!("{}-{}", sys::brand::name(), unique()?);
        let mut child = Command::new(runtime)
            .args(["run", "-i", "--name", &name])
            .args(self.confined()?)
            .args([self.settings.image.as_str(), "cat"])
            .envs(self.settings.variables.iter().cloned())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                format!("the sandbox needs {runtime}, which could not start ({error}); install it, or turn the sandbox off in config.json with \"sandbox\": \"off\"")
            })?;
        let open = child.stdin.take();
        let start = Instant::now();
        while start.elapsed() < READY {
            if let Ok(Some(_)) = child.try_wait() {
                return Err(format!("the sandbox did not start: {}", complained(child)));
            }
            if self.answers(&name, &["true"]) {
                drain(&mut child);
                return Ok(Running {
                    name,
                    child,
                    _open: open,
                });
            }
            thread::sleep(POLL);
        }
        let _ = child.kill();
        let _ = child.wait();
        Err("the sandbox took over ten minutes to start; pull its image first".to_string())
    }

    fn answers(&self, name: &str, asked: &[&str]) -> bool {
        Command::new(&self.settings.runtime)
            .args(["exec", name])
            .args(asked)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    fn container(&self) -> Result<String, String> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = running.as_mut()
            && matches!(kept.child.try_wait(), Ok(None))
        {
            return Ok(kept.name.clone());
        }
        let mut open = self.beside.as_ref().map(|open| {
            let held = open.lock();
            held.unwrap_or_else(PoisonError::into_inner)
        });
        drop(open.as_mut().and_then(|open| open.take()));
        let started = self.started()?;
        let name = started.name.clone();
        *running = Some(started);
        Ok(name)
    }

    pub(crate) fn housed(&self) -> Result<Housed, String> {
        let owner = fs::metadata(&self.root)
            .map_err(|error| format!("cannot read {}: {error}", self.root))?;
        Ok(Housed {
            runtime: self.settings.runtime.clone(),
            container: self.container()?,
            user: (owner.uid(), owner.gid()),
        })
    }

    fn holds(&self, folder: &str) -> Result<(), String> {
        let folder = fs::canonicalize(folder)
            .map_err(|error| format!("cannot enter {folder}: {error}"))?
            .to_string_lossy()
            .into_owned();
        let mut held = std::iter::once(&self.root).chain(self.brought());
        if held.any(|each| under(each, &folder)) {
            return Ok(());
        }
        Err(format!(
            "{folder} is outside the sandbox, which holds only {}",
            self.root
        ))
    }

    pub(crate) fn command(
        &self,
        (script, command): (&str, &str),
        folder: &str,
        env: &[(&str, &str)],
    ) -> Result<(Command, Option<Beyond>), String> {
        if let Some(worker) = self.away.as_ref().and_then(Away::worker) {
            return Ok((self.sent(&worker, (script, command), folder, env)?, None));
        }
        let own = self.holds(folder).is_err();
        let container = self.container()?;
        if own && !self.answers(&container, &["test", "-d", folder]) {
            return Err(format!(
                "{folder} is not a folder of the sandbox; run the command in an existing folder"
            ));
        }
        let run = self.runs.fetch_add(1, Ordering::SeqCst).to_string();
        let runtime = &self.settings.runtime;
        let (mut inside, beyond) = inside(
            (runtime, &container, &run),
            (script, command),
            (folder, env),
        );
        inside.stderr(Stdio::null());
        Ok((inside, Some(beyond)))
    }

    pub fn once(
        &self,
        line: &str,
        folder: &str,
        env: &[(String, String)],
    ) -> Result<(Command, Single), String> {
        self.holds(folder)?;
        let name = format!("{}-{}", sys::brand::name(), unique()?);
        let mut command = Command::new(&self.settings.runtime);
        command
            .args(["run", "--name", &name])
            .args(self.confined()?);
        command.envs(self.settings.variables.iter().cloned());
        for (name, value) in env {
            command.args(["-e", name]).env(name, value);
        }
        command.args(["-w", folder, &self.settings.image, "sh", "-c"]);
        command.arg(format!("{LAY}{line}"));
        let runtime = self.settings.runtime.clone();
        Ok((command, Single { runtime, name }))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self._open = None;
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests;
