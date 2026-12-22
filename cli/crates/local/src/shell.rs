use crate::jobs::Jobs;
use crate::process::Opened;
use crate::sandbox::{Beyond, Sandbox};
pub use crate::started::Grant;
use crate::started::{Started, stop_group};
use sdk::ports::{self, Job, Output, Printed, Progress, Watch};
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const LIMIT: usize = 1_000_000;
const CHUNK: usize = 4096;
const REPORT: Duration = Duration::from_millis(100);
const POLL: Duration = Duration::from_millis(10);
const MERGE: &str = "exec 2>&1; eval \"$1\"";
const KEEP: &str = "eval \"$1\"";
const NO_FROZEN: &str =
    "plan mode runs commands only in a sandbox; turn the sandbox on, or wait for the approval";
const STOPPED: i32 = 130;

enum Ended {
    Exited(i32),
    Stopped,
    TimedOut,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Streams {
    Merged,
    Talking,
}

#[derive(Default)]
pub struct Shell {
    jobs: Jobs,
    environment: Vec<(String, String)>,
    sandbox: Option<Sandbox>,
    frozen: Option<Sandbox>,
    grant: Grant,
}

impl Shell {
    pub fn new(environment: Vec<(String, String)>) -> Shell {
        Shell {
            environment,
            ..Shell::default()
        }
    }

    pub fn confined(self, sandbox: Sandbox) -> Shell {
        Shell {
            frozen: Some(sandbox.frozen()),
            sandbox: Some(sandbox),
            ..self
        }
    }

    pub fn grant(&self) -> Grant {
        self.grant.clone()
    }

    fn line(
        &self,
        (script, command): (&str, &str),
        folder: &str,
        env: &[(&str, &str)],
    ) -> Result<(Command, Option<Beyond>), String> {
        let frozen = toolbox::tasks::frozen();
        if env.iter().any(|(name, _)| *name == frozen) {
            let sandbox = self.frozen.as_ref().ok_or(NO_FROZEN)?;
            let (line, beyond) = sandbox.command((script, command), folder, env)?;
            return Ok((line, Some(beyond)));
        }
        let ours = self.grant.taken(command);
        if let Some(sandbox) = self.sandbox.as_ref().filter(|_| !ours) {
            let (line, beyond) = sandbox.command((script, command), folder, env)?;
            return Ok((line, Some(beyond)));
        }
        let mut line = Command::new("/bin/sh");
        line.args(["-c", script, "sh", command])
            .current_dir(folder)
            .env_clear()
            .envs(self.environment.iter().cloned())
            .envs(env.iter().copied());
        Ok((line, None))
    }

    fn spawn(
        &self,
        command: &str,
        folder: &str,
        env: &[(&str, &str)],
        streams: Streams,
    ) -> Result<Started, String> {
        if command.trim().is_empty() || command.contains('\0') {
            return Err("the command is empty or has a NUL byte; give a command line".to_string());
        }
        if self.sandbox.is_none() && !Path::new(folder).is_dir() {
            return Err(format!(
                "{folder} is not a folder; run the command in an existing folder"
            ));
        }
        let (script, stdin) = match streams {
            Streams::Merged => (MERGE, Stdio::null()),
            Streams::Talking => (KEEP, Stdio::piped()),
        };
        let (mut line, beyond) = self.line((script, command), folder, env)?;
        line.stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map(|child| Started::new(child, beyond))
            .map_err(|error| format!("could not start sh: {error}; check that sh is installed"))
    }
}

type Heard = Arc<Mutex<Vec<u8>>>;

fn held(heard: &Heard) -> MutexGuard<'_, Vec<u8>> {
    heard.lock().unwrap_or_else(PoisonError::into_inner)
}

fn collect(child: &mut Started) -> Result<(Heard, thread::JoinHandle<()>), String> {
    let mut pipe = child
        .stdout
        .take()
        .ok_or("the command output could not be read; try again")?;
    let heard = Heard::default();
    let kept = Arc::clone(&heard);
    let reader = thread::spawn(move || {
        let mut chunk = [0_u8; CHUNK];
        while let Ok(count @ 1..) = pipe.read(&mut chunk) {
            let mut text = held(&kept);
            let room = LIMIT.saturating_sub(text.len());
            text.extend_from_slice(&chunk[..count.min(room)]);
        }
    });
    Ok((heard, reader))
}

struct Teller<'a> {
    watch: &'a Watch<'a>,
    told: usize,
    at: Instant,
}

impl Teller<'_> {
    fn tell(&mut self, heard: &Heard) {
        if self.at.elapsed() < REPORT {
            return;
        }
        let text = held(heard);
        if text.len() == self.told {
            return;
        }
        self.told = text.len();
        self.at = Instant::now();
        let shown = String::from_utf8_lossy(&text).into_owned();
        drop(text);
        (self.watch.printed)(&shown);
    }
}

fn wait(child: &mut Started, timeout_ms: u64, watch: &Watch, heard: &Heard) -> Ended {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut teller = Teller {
        watch,
        told: 0,
        at: Instant::now(),
    };
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ended::Exited(status.code().unwrap_or(-1)),
            Ok(None) if (watch.stop)() => return Ended::Stopped,
            Ok(None) if Instant::now() < deadline => {
                teller.tell(heard);
                thread::sleep(POLL);
            }
            _ => return Ended::TimedOut,
        }
    }
}

impl Shell {
    fn execute(
        &self,
        (command, folder, env): (&str, &str, &[(&str, &str)]),
        timeout_ms: u64,
        watch: &Watch,
    ) -> Result<Output, String> {
        let mut child = self.spawn(command, folder, env, Streams::Merged)?;
        let (heard, reader) = collect(&mut child)?;
        let ended = wait(&mut child, timeout_ms, watch, &heard);
        if !matches!(ended, Ended::Exited(_)) {
            stop_group(&mut child);
        }
        let _ = reader.join();
        let text = String::from_utf8_lossy(&held(&heard)).into_owned();
        match ended {
            Ended::Exited(status) => Ok(Output { status, text }),
            Ended::Stopped => Ok(Output {
                status: STOPPED,
                text,
            }),
            Ended::TimedOut => Err(timed_out(timeout_ms, &text)),
        }
    }
}

fn timed_out(timeout_ms: u64, text: &str) -> String {
    let said = format!(
        "the command timed out after {timeout_ms} ms and was killed; raise the timeout or run something shorter"
    );
    if text.trim().is_empty() {
        return said;
    }
    format!("{said}; it printed this before:\n{text}")
}

impl ports::Shell for Shell {
    fn run_with(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        env: &[(&str, &str)],
    ) -> Result<Output, String> {
        let watch = Watch {
            stop: &|| false,
            printed: &|_| {},
        };
        self.execute((command, folder, env), timeout_ms, &watch)
    }

    fn run_watched(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        env: &[(&str, &str)],
        watch: &Watch,
    ) -> Result<Output, String> {
        self.execute((command, folder, env), timeout_ms, watch)
    }

    fn start(&self, command: &str, folder: &str) -> Result<String, String> {
        self.start_with(command, folder, &[])
    }

    fn start_with(
        &self,
        command: &str,
        folder: &str,
        env: &[(&str, &str)],
    ) -> Result<String, String> {
        self.jobs
            .add(command, self.spawn(command, folder, env, Streams::Merged)?)
    }

    fn read(&self, id: &str) -> Result<Progress, String> {
        self.jobs.read(id)
    }

    fn stop(&self, id: &str) -> Result<Progress, String> {
        self.jobs.stop(id)
    }

    fn log(&self, id: &str) -> Result<String, String> {
        self.jobs.log(id)
    }

    fn printed(&self, id: &str, from: Option<u64>) -> Result<Printed, String> {
        self.jobs.printed(id, from)
    }

    fn keep(&self, text: &str) -> Option<String> {
        match self.sandbox {
            Some(_) => None,
            None => crate::kept::keep(text),
        }
    }

    fn jobs(&self) -> Vec<Job> {
        self.jobs.list()
    }

    fn open(&self, command: &str, folder: &str) -> Result<Box<dyn ports::Process>, String> {
        let child = self.spawn(command, folder, &[], Streams::Talking)?;
        Ok(Box::new(Opened::new(child)?))
    }
}

#[cfg(test)]
mod tests;
