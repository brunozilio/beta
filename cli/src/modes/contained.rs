use super::Mode;
use super::accept_edits::AcceptEdits;
use super::leaving::leaves;
use crate::hooks::guardrails::{INSIDE, landing};
use json::Value;
use sdk::Attempt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const MOST: usize = 64;

#[derive(Default)]
struct Kept {
    on: AtomicBool,
    allowed: Mutex<Vec<(String, String)>>,
}

#[derive(Clone, Default)]
pub struct Contained(Arc<Kept>);

fn stays(attempt: &Attempt) -> bool {
    let command = attempt.args.get("command").and_then(Value::as_str);
    let command = command.filter(|_| INSIDE.contains(&attempt.tool));
    command.is_some_and(|command| !leaves(command) && landing(attempt, command))
}

impl Contained {
    pub fn begin(&self) {
        self.0.on.store(true, Ordering::SeqCst);
    }

    fn allowed(&self) -> MutexGuard<'_, Vec<(String, String)>> {
        let allowed = self.0.allowed.lock();
        allowed.unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn allows(&self, mode: &str, attempt: &Attempt) -> bool {
        let on = self.0.on.load(Ordering::SeqCst) && mode == AcceptEdits.name();
        if !on || !stays(attempt) {
            return false;
        }
        let mut allowed = self.allowed();
        if allowed.len() >= MOST {
            allowed.remove(0);
        }
        allowed.push((attempt.tool.to_string(), attempt.args.to_json()));
        true
    }

    pub fn asked(&self, tool: &str) {
        let mut allowed = self.allowed();
        if let Some(at) = allowed.iter().rposition(|(each, _)| each == tool) {
            allowed.remove(at);
        }
    }

    pub fn ran(&self, tool: &str, args: &str) -> bool {
        let mut allowed = self.allowed();
        let same = |(name, given): &(String, String)| name == tool && given == args;
        let found = allowed.iter().position(same);
        found.map(|at| allowed.remove(at)).is_some()
    }
}

#[cfg(test)]
mod tests;
