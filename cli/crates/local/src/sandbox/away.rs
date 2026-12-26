use super::{Posture, Sandbox};
use crate::capture::Shot;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const GONE: &str = "away";
const LOOK: Duration = Duration::from_millis(500);
const LONGEST: Duration = Duration::from_secs(30 * 60);
const CANCELLED: &str = "the command was stopped while the task waited for its worker";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Away {
    pub program: PathBuf,
    pub placed: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Worker {
    id: String,
    name: String,
    gone: bool,
}

impl Away {
    pub(super) fn worker(&self) -> Option<Worker> {
        let text = fs::read_to_string(&self.placed).ok()?;
        let mut lines = text.lines();
        let id = lines.next().filter(|id| !id.is_empty())?.to_string();
        Some(Worker {
            name: lines.next().unwrap_or(&id).to_string(),
            gone: lines.next() == Some(GONE),
            id,
        })
    }
}

impl Sandbox {
    pub fn placed(self, away: Away) -> Sandbox {
        Sandbox {
            away: Some(away),
            ..self
        }
    }

    pub fn elsewhere(&self) -> Option<String> {
        let worker = self.away.as_ref().and_then(Away::worker);
        worker.map(|worker| worker.name)
    }

    pub(crate) fn awaited(&self, stop: &dyn Fn() -> bool) -> Result<(), String> {
        let since = Instant::now();
        let gone = |away: &Away| away.worker().is_some_and(|worker| worker.gone);
        while self.away.as_ref().is_some_and(gone) && since.elapsed() < LONGEST {
            if stop() {
                return Err(CANCELLED.to_string());
            }
            thread::sleep(LOOK);
        }
        Ok(())
    }

    pub(super) fn sent(
        &self,
        worker: &Worker,
        (script, command): (&str, &str),
        folder: &str,
        env: &[(&str, &str)],
    ) -> Result<Command, String> {
        let program = self.away.as_ref().map(|away| &away.program);
        let mut line = Command::new(program.ok_or("no program runs commands on a worker")?);
        line.args(["worker", "run", &worker.id, &worker.name, &self.root]);
        line.args([folder, &self.settings.image, script, command]);
        line.args(match self.posture {
            Posture::Open => None,
            Posture::Frozen => Some("--frozen"),
            Posture::Draft => Some("--draft"),
        });
        let offline = self.settings.network == super::network::Network::Off;
        line.args(["--offline"].iter().filter(|_| offline));
        for folder in &self.settings.mounts {
            line.args(["--with", folder]);
        }
        let own = self.settings.variables.iter();
        let own = own.map(|(name, value)| (name.as_str(), value.as_str()));
        for (name, value) in own.chain(env.iter().copied()) {
            line.args(["--env", name]).env(name, value);
        }
        line.stderr(Stdio::piped());
        Ok(line)
    }

    pub(crate) fn pictured(&self, shot: &Shot) -> Result<Option<Command>, String> {
        let Some(worker) = self.away.as_ref().and_then(Away::worker) else {
            return Ok(None);
        };
        let mut line = self.sent(&worker, ("", ""), &self.root, &[])?;
        let sizes = [shot.width, shot.height].map(|size| size.to_string());
        line.args(["--shot", &shot.port.to_string(), &shot.path])
            .args(sizes)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        Ok(Some(line))
    }
}

#[cfg(test)]
mod tests;
