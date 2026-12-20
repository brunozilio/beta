use std::fs;
use std::os::unix::fs::MetadataExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

mod places;

use places::{bound, complained, drain, hidden, linked, under, unique};

const READY: Duration = Duration::from_secs(600);
const POLL: Duration = Duration::from_millis(100);
const PROCESSES: &str = "1024";
const HOME: &str = "/tmp";
const ENTER: &str = "echo $$ > \"/tmp/.run-$RUN_ID\"; exec sh -c \"$0\" sh \"$1\"";
const END: &str = "n=0; while [ ! -s \"/tmp/.run-$0\" ] && [ $n -lt 40 ]; do sleep 0.05; n=$((n+1)); done; kill -KILL -- \"-$(cat \"/tmp/.run-$0\")\" 2>/dev/null; rm -f \"/tmp/.run-$0\"";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub runtime: String,
    pub image: String,
    pub network: bool,
    pub memory: String,
    pub cpus: String,
    pub mounts: Vec<String>,
    pub variables: Vec<(String, String)>,
}

pub struct Beyond {
    runtime: String,
    container: String,
    run: String,
}

impl Beyond {
    pub(crate) fn end(&self) {
        let _ = Command::new(&self.runtime)
            .args(["exec", &self.container, "sh", "-c", END, &self.run])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

pub struct Single {
    runtime: String,
    name: String,
}

impl Single {
    pub fn end(&self) {
        let _ = Command::new(&self.runtime)
            .args(["rm", "-f", &self.name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

struct Running {
    name: String,
    child: Child,
    _open: Option<ChildStdin>,
}

#[derive(Clone)]
pub struct Sandbox {
    settings: Settings,
    root: String,
    hidden: Vec<String>,
    running: Arc<Mutex<Option<Running>>>,
    runs: Arc<AtomicU64>,
}

impl Sandbox {
    pub fn new(settings: Settings, root: &str) -> Sandbox {
        Sandbox {
            settings,
            root: root.to_string(),
            hidden: Vec::new(),
            running: Arc::default(),
            runs: Arc::default(),
        }
    }

    pub fn hiding(mut self, folder: &str) -> Sandbox {
        self.hidden.push(folder.to_string());
        self
    }

    fn masks(&self) -> Result<Vec<String>, String> {
        let mut masks = Vec::new();
        for folder in &self.hidden {
            let real = fs::canonicalize(folder).map(|real| real.to_string_lossy().into_owned());
            for each in std::iter::once(folder.clone()).chain(real.ok()) {
                if under(&each, &self.root) {
                    return Err(format!(
                        "the sandbox cannot hold {}, which is inside {each}, where the program keeps its own settings and sign-ins; open the session in a project folder",
                        self.root
                    ));
                }
                if under(&self.root, &each) && !masks.contains(&each) {
                    masks.push(each);
                }
            }
        }
        masks.iter().map(|folder| hidden(folder)).collect()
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
        given("--user", format!("{}:{}", owner.uid(), owner.gid()));
        if self.settings.runtime.ends_with("podman") {
            given("--userns", "keep-id".to_string());
        }
        if !self.settings.network {
            given("--network", "none".to_string());
        }
        for (name, value) in [
            ("--memory", &self.settings.memory),
            ("--cpus", &self.settings.cpus),
        ] {
            if !value.is_empty() {
                given(name, value.clone());
            }
        }
        given("--mount", bound(&self.root, false)?);
        if let Some(folder) = linked(&self.root) {
            given("--mount", bound(&folder, false)?);
        }
        for mask in self.masks()? {
            given("--mount", mask);
        }
        for folder in &self.settings.mounts {
            given("--mount", bound(folder, true)?);
        }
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
            if self.answers(&name) {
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

    fn answers(&self, name: &str) -> bool {
        Command::new(&self.settings.runtime)
            .args(["exec", name, "true"])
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
        let started = self.started()?;
        let name = started.name.clone();
        *running = Some(started);
        Ok(name)
    }

    fn holds(&self, folder: &str) -> Result<(), String> {
        let folder = fs::canonicalize(folder)
            .map_err(|error| format!("cannot enter {folder}: {error}"))?
            .to_string_lossy()
            .into_owned();
        let mut held = std::iter::once(&self.root).chain(&self.settings.mounts);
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
    ) -> Result<(Command, Beyond), String> {
        self.holds(folder)?;
        let container = self.container()?;
        let run = self.runs.fetch_add(1, Ordering::SeqCst).to_string();
        let mut inside = Command::new(&self.settings.runtime);
        inside.args(["exec", "-i", "-w", folder]);
        inside.args(["-e", &format!("RUN_ID={run}")]);
        for (name, value) in env {
            inside.args(["-e", name]).env(name, value);
        }
        inside.args([&container, "sh", "-c", ENTER, script, command]);
        let beyond = Beyond {
            runtime: self.settings.runtime.clone(),
            container,
            run,
        };
        Ok((inside, beyond))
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
        command.args(["-w", folder, &self.settings.image, "sh", "-c", line]);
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
