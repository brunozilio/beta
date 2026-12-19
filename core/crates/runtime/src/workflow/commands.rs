mod runs;

pub use runs::{Backoff, ChildRun, StepRun, UndoRun};

use crate::workflow::apply::undo_policy;
use crate::workflow::names::{child_run, retry_timer, undo_key, undo_timer};
use crate::workflow::state::{Cursor, Stage, State};
use json::Value;
use sdk::workflow::idempotency::key;
use sdk::workflow::{Definition, Kind, Node, Policy};

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    RunStep(StepRun),
    ScheduleRetry(Backoff),
    StartChild(ChildRun),
    Compensate(UndoRun),
    AwaitChild(ChildRun),
    CancelChild { run: String },
}

impl Command {
    pub fn advances(&self) -> bool {
        !matches!(self, Command::AwaitChild(_) | Command::CancelChild { .. })
    }

    pub fn reruns(&self) -> bool {
        match self {
            Command::RunStep(step) => step.scheduled,
            Command::Compensate(undo) => undo.scheduled,
            _ => false,
        }
    }
}

pub(crate) fn commands(
    def: &Definition,
    run: &str,
    state: &State,
    now: i64,
) -> Result<Vec<Command>, String> {
    let mut found = Vec::new();
    if state.finished.is_none() {
        if state.frozen() {
            found.extend(undo_command(def, run, state, now)?);
        } else {
            for cursor in &state.cursors {
                found.extend(cursor_command(def, run, cursor, now));
            }
        }
    }
    let abandoned = state
        .children
        .iter()
        .filter(|child| !state.owns_child(&child.run));
    found.extend(abandoned.map(|child| Command::CancelChild {
        run: child.run.clone(),
    }));
    Ok(found)
}

fn cursor_command(def: &Definition, run: &str, cursor: &Cursor, now: i64) -> Option<Command> {
    let node = def.node(&cursor.node)?;
    let (id, visit) = (node.id.clone(), cursor.visit);
    let step = |attempt: u32, key: String, input: Value, policy: &Policy, scheduled: bool| {
        Command::RunStep(StepRun {
            node: id.clone(),
            visit,
            attempt,
            key,
            input,
            timeout: timeout(policy, cursor.first_scheduled, now),
            scheduled,
        })
    };
    match (&cursor.stage, &node.kind) {
        (Stage::Ready { attempt }, Kind::Step { policy, .. }) => {
            let key = key(run, &id, visit, *attempt);
            Some(step(*attempt, key, cursor.carry.clone(), policy, false))
        }
        (
            Stage::Running {
                attempt,
                key,
                input,
            },
            Kind::Step { policy, .. },
        ) => Some(step(*attempt, key.clone(), input.clone(), policy, true)),
        (
            Stage::Backoff {
                failed,
                timer: None,
            },
            Kind::Step { policy, .. },
        ) => Some(Command::ScheduleRetry(Backoff {
            timer: retry_timer(&id, visit, *failed),
            node: id.clone(),
            visit,
            failed: *failed,
            retry: policy.retry.clone(),
        })),
        (Stage::Entered | Stage::Child { .. }, Kind::Sub { .. }) => {
            child_command(run, cursor, node)
        }
        _ => None,
    }
}

fn child_command(run: &str, cursor: &Cursor, node: &Node) -> Option<Command> {
    let Kind::Sub {
        workflow, version, ..
    } = &node.kind
    else {
        return None;
    };
    let child = |child: String| ChildRun {
        run: child,
        node: node.id.clone(),
        visit: cursor.visit,
        workflow: workflow.clone(),
        version: *version,
        input: cursor.carry.clone(),
    };
    match &cursor.stage {
        Stage::Child { run } => Some(Command::AwaitChild(child(run.clone()))),
        _ => Some(Command::StartChild(child(child_run(
            run,
            &node.id,
            cursor.visit,
        )))),
    }
}

fn undo_command(
    def: &Definition,
    run: &str,
    state: &State,
    now: i64,
) -> Result<Option<Command>, String> {
    let Some(item) = state.current() else {
        return Ok(None);
    };
    let policy = undo_policy(def, &item.undo)?;
    let compensation = &state.compensation;
    let undo = |attempt: u32, key: String, scheduled: bool| {
        Command::Compensate(UndoRun {
            node: item.node.clone(),
            visit: item.visit,
            undo: item.undo.clone(),
            attempt,
            key,
            input: item.output.clone(),
            timeout: timeout(policy, compensation.first_scheduled, now),
            scheduled,
        })
    };
    Ok(match &compensation.stage {
        Stage::Ready { attempt } => {
            let key = undo_key(run, &item.node, &item.undo, item.visit, *attempt);
            Some(undo(*attempt, key, false))
        }
        Stage::Running { attempt, key, .. } => Some(undo(*attempt, key.clone(), true)),
        Stage::Backoff {
            failed,
            timer: None,
        } => Some(Command::ScheduleRetry(Backoff {
            timer: undo_timer(&item.node, item.visit, *failed),
            node: item.node.clone(),
            visit: item.visit,
            failed: *failed,
            retry: policy.retry.clone(),
        })),
        _ => None,
    })
}

pub(crate) fn timeout(policy: &Policy, first: Option<i64>, now: i64) -> Option<u64> {
    let left = policy.schedule_to_close.map(|limit| match first {
        Some(first) => {
            let deadline = first.saturating_add_unsigned(limit);
            u64::try_from(deadline.saturating_sub(now)).unwrap_or(0)
        }
        None => limit,
    });
    match (policy.start_to_close, left) {
        (Some(attempt), Some(left)) => Some(attempt.min(left)),
        (attempt, left) => attempt.or(left),
    }
}

#[cfg(test)]
mod tests;
