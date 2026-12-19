mod end;
mod flow;
mod step;
mod undo;
mod wait;

pub(crate) use flow::{choose, enter};
pub(crate) use undo::undo_policy;

use crate::workflow::state::{Cursor, State, locate};
use sdk::workflow::{Definition, Event, Kind, Policy};

pub(crate) struct Folder<'a> {
    def: &'a Definition,
    state: &'a mut State,
    at: i64,
}

pub(crate) struct Item<'a> {
    node: &'a str,
    visit: u32,
    undo: &'a str,
    attempt: u32,
}

pub(crate) fn apply(
    def: &Definition,
    state: &mut State,
    event: &Event,
    at: i64,
) -> Result<(), String> {
    #[cfg(test)]
    crate::workflow::testing::count_applied();
    let mut folder = Folder { def, state, at };
    folder.event(event)
}

impl Folder<'_> {
    fn event(&mut self, event: &Event) -> Result<(), String> {
        if self.state.finished.is_some() {
            return end::after(event);
        }
        match event {
            Event::StepScheduled {
                node,
                visit,
                attempt,
                key,
                input,
            } => self.scheduled(node, *visit, *attempt, key, input),
            Event::StepCompleted {
                node,
                visit,
                attempt,
                output,
            } => self.completed(node, *visit, *attempt, output),
            Event::StepFailed {
                node,
                visit,
                attempt,
                failure,
            } => self.failed(node, *visit, *attempt, failure),
            Event::TimerScheduled {
                timer,
                node,
                visit,
                cause,
                at,
            } => self.timer(timer, node, *visit, *cause, *at),
            Event::TimerFired { timer } => self.fired(timer),
            Event::SignalReceived { name, payload } => {
                self.receive(name, payload);
                Ok(())
            }
            Event::SignalTaken { name, node, visit } => self.taken(name, node, *visit),
            _ => self.rest(event),
        }
    }

    fn rest(&mut self, event: &Event) -> Result<(), String> {
        match event {
            Event::ChildStarted {
                node,
                visit,
                run,
                workflow,
                version,
                ..
            } => self.child(node, *visit, run, workflow, *version),
            Event::ChildFinished {
                node,
                visit,
                run,
                result,
            } => self.child_finished(node, *visit, run, result),
            Event::Transitioned { from, to } => self.transitioned(from, to),
            Event::BranchStarted {
                node,
                visit,
                branch,
            } => self.started(node, *visit, branch),
            Event::BranchJoined {
                node,
                visit,
                branch,
            } => self.joined(node, *visit, branch),
            _ => self.ends(event),
        }
    }

    fn ends(&mut self, event: &Event) -> Result<(), String> {
        match event {
            Event::CompensationScheduled {
                node,
                visit,
                undo,
                attempt,
                key,
            } => self.undo_scheduled(&Item::of(node, *visit, undo, *attempt), key),
            Event::CompensationCompleted {
                node,
                visit,
                undo,
                attempt,
            } => self.undo_completed(&Item::of(node, *visit, undo, *attempt)),
            Event::CompensationFailed {
                node,
                visit,
                undo,
                attempt,
                failure,
            } => self.undo_failed(&Item::of(node, *visit, undo, *attempt), failure),
            Event::CancelRequested { .. } => {
                self.cancel();
                Ok(())
            }
            Event::WorkflowCompleted { output } => self.workflow_completed(output),
            Event::WorkflowFailed { .. } => self.workflow_failed(event),
            Event::WorkflowCancelled => self.workflow_cancelled(),
            _ => Err(
                "the run is started twice; a journal holds one WorkflowStarted, first".to_string(),
            ),
        }
    }

    fn cursor(&mut self, node: &str, visit: u32) -> Result<&mut Cursor, String> {
        locate(&mut self.state.cursors, node, visit)
    }
}

impl<'a> Item<'a> {
    fn of(node: &'a str, visit: u32, undo: &'a str, attempt: u32) -> Item<'a> {
        Item {
            node,
            visit,
            undo,
            attempt,
        }
    }
}

pub(crate) fn step_policy<'a>(
    def: &'a Definition,
    node: &str,
) -> Result<(&'a Policy, Option<&'a String>), String> {
    match def.node(node).map(|found| &found.kind) {
        Some(Kind::Step {
            policy, on_error, ..
        }) => Ok((policy, on_error.as_ref())),
        _ => Err(format!(
            "{node} is not a step of {} version {}",
            def.name, def.version
        )),
    }
}

#[cfg(test)]
mod tests;
