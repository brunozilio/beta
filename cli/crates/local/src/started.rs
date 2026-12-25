use crate::sandbox::Beyond;
use std::ops::{Deref, DerefMut};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(10);
const SWEEPS: usize = 100;

#[derive(Clone, Default)]
pub struct Grant(Arc<Mutex<Vec<String>>>);

impl Grant {
    pub fn allow(&self, command: &str) {
        let mut allowed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        allowed.push(command.to_string());
    }

    pub(crate) fn taken(&self, command: &str) -> bool {
        let mut allowed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let found = allowed.iter().position(|each| each == command);
        found.map(|at| allowed.remove(at)).is_some()
    }
}

pub(crate) struct Started {
    child: Child,
    beyond: Option<Beyond>,
}

impl Started {
    pub(crate) fn new(child: Child, beyond: Option<Beyond>) -> Started {
        Started { child, beyond }
    }
}

impl Deref for Started {
    type Target = Child;

    fn deref(&self) -> &Child {
        &self.child
    }
}

impl DerefMut for Started {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.child
    }
}

pub(crate) fn timed_out(timeout_ms: u64, text: &str) -> String {
    let said = format!(
        "the command timed out after {timeout_ms} ms and was killed; raise the timeout or run something shorter"
    );
    if text.trim().is_empty() {
        return said;
    }
    format!("{said}; it printed this before:\n{text}")
}

fn kill(group: &str) -> bool {
    Command::new("kill")
        .args(["-KILL", "--", group])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

pub(crate) fn stop_group(child: &mut Started) -> Option<ExitStatus> {
    if let Some(beyond) = &child.beyond {
        beyond.end();
    }
    let group = format!("-{}", child.id());
    kill(&group);
    let _ = child.kill();
    let status = child.wait().ok();
    sweep(&group);
    status
}

pub(crate) fn stop_orphans(child: &Started) {
    if let Some(beyond) = &child.beyond {
        beyond.end();
    }
    sweep(&format!("-{}", child.id()));
}

fn sweep(group: &str) {
    for _ in 0..SWEEPS {
        if !kill(group) {
            break;
        }
        thread::sleep(POLL);
    }
}
