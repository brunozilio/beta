use crate::workflow::apply::choose;
use crate::workflow::judge::until;
use crate::workflow::names::{sleep_timer, timeout_timer};
use crate::workflow::state::{Cursor, Ending, Stage, State};
use sdk::workflow::{Cause, Definition, Event, Failure, Kind, Node};

pub(crate) fn next_event(def: &Definition, state: &State, now: i64) -> Option<Event> {
    if state.finished.is_some() {
        return None;
    }
    if state.frozen() {
        return compensation_event(state, now);
    }
    state.cursors.iter().find_map(|cursor| {
        let node = def.node(&cursor.node)?;
        cursor_event(def, state, cursor, node, now)
    })
}

fn cursor_event(
    def: &Definition,
    state: &State,
    cursor: &Cursor,
    node: &Node,
    now: i64,
) -> Option<Event> {
    let room = state.transitions < def.max_transitions;
    let moving = |to: &str| {
        room.then(|| Event::Transitioned {
            from: node.id.clone(),
            to: to.to_string(),
        })
    };
    match (&cursor.stage, &node.kind) {
        (Stage::Done, _) => match (&node.next, cursor.frames.last()) {
            (Some(next), _) => moving(next),
            (None, Some(frame)) => Some(Event::BranchJoined {
                node: frame.parallel.clone(),
                visit: frame.visit,
                branch: frame.branch.clone(),
            }),
            (None, None) => Some(Event::WorkflowCompleted {
                output: cursor.carry.clone(),
            }),
        },
        (Stage::Failed { .. }, kind) => kind.on_error().and_then(|to| moving(to)),
        (Stage::Entered, Kind::Branch { cases, otherwise }) => {
            choose(cases, otherwise.as_deref(), &state.value()).and_then(moving)
        }
        (Stage::Entered, _) => entered(state, cursor, node, now),
        (Stage::Waiting { timer }, _) => waiting(state, cursor, node, timer, now),
        (
            Stage::Backoff {
                timer: Some(timer), ..
            },
            _,
        ) => fire(state, timer, now),
        _ => None,
    }
}

fn entered(state: &State, cursor: &Cursor, node: &Node, now: i64) -> Option<Event> {
    let timer = |cause: Cause, timer: String, at: i64| {
        Some(Event::TimerScheduled {
            timer,
            node: node.id.clone(),
            visit: cursor.visit,
            cause,
            at,
        })
    };
    let sleep = sleep_timer(&node.id, cursor.visit);
    match &node.kind {
        Kind::Parallel { branches, .. } => {
            let started = state
                .fan(&node.id, cursor.visit)
                .map_or(0, |fan| fan.started);
            branches.get(started).map(|branch| Event::BranchStarted {
                node: node.id.clone(),
                visit: cursor.visit,
                branch: branch.clone(),
            })
        }
        Kind::Sleep { duration } => {
            timer(Cause::Sleep, sleep, now.saturating_add_unsigned(*duration))
        }
        Kind::Until { at } => timer(Cause::Sleep, sleep, until(at, &state.value())?),
        Kind::Signal { name, timeout } => match (taken(state, cursor, name), timeout) {
            (Some(event), _) => Some(event),
            (None, Some(timeout)) => {
                let id = timeout_timer(&node.id, cursor.visit);
                timer(Cause::Timeout, id, now.saturating_add_unsigned(*timeout))
            }
            (None, None) => None,
        },
        _ => None,
    }
}

fn waiting(state: &State, cursor: &Cursor, node: &Node, timer: &str, now: i64) -> Option<Event> {
    let Kind::Signal { name, .. } = &node.kind else {
        return fire(state, timer, now);
    };
    let due = state
        .timers
        .iter()
        .find(|held| held.id == timer)
        .map(|held| held.at);
    let first = state.received.iter().find(|held| held.name == *name);
    match (first, due) {
        (Some(received), Some(due)) if received.at <= due => taken(state, cursor, name),
        (_, Some(due)) if due <= now => fire(state, timer, now),
        (Some(_), _) => taken(state, cursor, name),
        _ => None,
    }
}

fn taken(state: &State, cursor: &Cursor, name: &str) -> Option<Event> {
    let waiting = state.received.iter().any(|held| held.name == name);
    waiting.then(|| Event::SignalTaken {
        name: name.to_string(),
        node: cursor.node.clone(),
        visit: cursor.visit,
    })
}

fn fire(state: &State, timer: &str, now: i64) -> Option<Event> {
    let due = state
        .timers
        .iter()
        .any(|held| held.id == timer && held.at <= now);
    due.then(|| Event::TimerFired {
        timer: timer.to_string(),
    })
}

fn compensation_event(state: &State, now: i64) -> Option<Event> {
    if state.current().is_none() {
        return ended(state);
    }
    match &state.compensation.stage {
        Stage::Backoff {
            timer: Some(timer), ..
        } => fire(state, timer, now),
        _ => None,
    }
}

fn ended(state: &State) -> Option<Event> {
    match state.ending.as_ref()? {
        Ending::Cancelled => Some(Event::WorkflowCancelled),
        Ending::Failed(failure) => {
            let failures = &state.compensation.failures;
            let message = if failures.is_empty() {
                failure.message.clone()
            } else {
                format!(
                    "{}; compensation failed too: {}",
                    failure.message,
                    failures.join("; ")
                )
            };
            Some(Event::WorkflowFailed {
                failure: Failure {
                    message,
                    ..failure.clone()
                },
            })
        }
    }
}

#[cfg(test)]
mod tests;
