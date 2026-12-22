use super::Mode;
use super::accept_edits::AcceptEdits;
use super::leaving::leaves;
use super::plan::Plan;
use crate::hooks::guardrails::{INSIDE, landing};
use json::Value;
use sdk::Attempt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const MOST: usize = 64;

#[derive(Default)]
struct Kept {
    on: AtomicBool,
    inside: AtomicBool,
    planning: AtomicBool,
    frozen: Mutex<Vec<(String, String)>>,
    allowed: Mutex<Vec<(String, String)>>,
}

#[derive(Clone, Default)]
pub struct Contained(Arc<Kept>);

fn stays(attempt: &Attempt) -> bool {
    let command = attempt.args.get("command").and_then(Value::as_str);
    let command = command.filter(|_| INSIDE.contains(&attempt.tool));
    command.is_some_and(|command| !leaves(command) && landing(attempt, command))
}

fn kept(calls: &mut Vec<(String, String)>, call: (String, String)) {
    if calls.len() >= MOST {
        calls.remove(0);
    }
    calls.push(call);
}

impl Contained {
    pub fn begin(&self) {
        self.0.on.store(true, Ordering::SeqCst);
    }

    pub fn enter(&self) {
        self.0.inside.store(true, Ordering::SeqCst);
    }

    pub fn inside(&self) -> bool {
        self.0.inside.load(Ordering::SeqCst)
    }

    pub(super) fn freezes(&self, mode: &str, attempt: &Attempt) -> bool {
        let given = attempt.args.get("command").and_then(Value::as_str);
        let on = self.0.on.load(Ordering::SeqCst) && INSIDE.contains(&attempt.tool);
        if !on || given.is_none() {
            return false;
        }
        let call = (attempt.tool.to_string(), attempt.args.to_json());
        let plans = mode == Plan.name();
        self.0.planning.store(plans, Ordering::SeqCst);
        let mut frozen = self.0.frozen.lock().unwrap_or_else(PoisonError::into_inner);
        frozen.retain(|each| *each != call);
        if plans {
            kept(&mut frozen, call.clone());
        }
        drop(frozen);
        if plans && !attempt.read_only {
            kept(&mut self.allowed(), call);
        }
        plans
    }

    pub(crate) fn frozen(&self, tool: &str, args: &Value) -> bool {
        let frozen = self.0.frozen.lock().unwrap_or_else(PoisonError::into_inner);
        if self.0.planning.load(Ordering::SeqCst) {
            return true;
        }
        let args = args.to_json();
        frozen
            .iter()
            .any(|(name, given)| name == tool && *given == args)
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
        let call = (attempt.tool.to_string(), attempt.args.to_json());
        kept(&mut self.allowed(), call);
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
