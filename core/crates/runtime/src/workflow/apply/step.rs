use super::{Folder, step_policy};
use crate::workflow::names::settle;
use crate::workflow::state::{Attempt, Completed, Ending, Stage, set};
use json::Value;
use sdk::workflow::{Failure, Kind};

impl Folder<'_> {
    pub(super) fn scheduled(
        &mut self,
        node: &str,
        visit: u32,
        attempt: u32,
        key: &str,
        input: &Value,
    ) -> Result<(), String> {
        if self.state.frozen() {
            return Err(format!(
                "step {node} is scheduled after the run began to end"
            ));
        }
        let at = self.at;
        let cursor = self.cursor(node, visit)?;
        if cursor.stage != (Stage::Ready { attempt }) {
            return Err(format!(
                "step {node} (visit {visit}) is scheduled for attempt {attempt}, which it was not ready to start"
            ));
        }
        cursor.stage = Stage::Running {
            attempt,
            key: key.to_string(),
            input: input.clone(),
        };
        cursor.first_scheduled.get_or_insert(at);
        self.state.attempts.push(Attempt {
            node: node.to_string(),
            visit,
            attempt,
            resolved: false,
        });
        Ok(())
    }

    pub(super) fn completed(
        &mut self,
        node: &str,
        visit: u32,
        attempt: u32,
        output: &Value,
    ) -> Result<(), String> {
        if !self.resolve(node, visit, attempt)? {
            return Ok(());
        }
        let undo = match self.def.node(node).map(|found| &found.kind) {
            Some(Kind::Step { undo, .. }) => undo.clone(),
            _ => None,
        };
        if self.state.frozen() {
            if let Some(undo) = undo {
                self.late(Completed {
                    node: node.to_string(),
                    visit,
                    undo,
                    output: output.clone(),
                });
            }
            return Ok(());
        }
        let cursor = self.cursor(node, visit)?;
        cursor.stage = Stage::Done;
        cursor.carry = output.clone();
        cursor.failure = None;
        set(&mut self.state.steps, node, output.clone());
        if let Some(undo) = undo {
            self.state.completed.push(Completed {
                node: node.to_string(),
                visit,
                undo,
                output: output.clone(),
            });
        }
        Ok(())
    }

    fn late(&mut self, done: Completed) {
        let state = &mut self.state;
        let compensation = &state.compensation;
        if !compensation.started {
            state.completed.push(done);
            return;
        }
        let next = match compensation.first_scheduled {
            Some(_) => compensation.index.saturating_add(1),
            None => compensation.index,
        };
        let at = state.completed.len().saturating_sub(next);
        state.completed.insert(at, done);
    }

    pub(super) fn failed(
        &mut self,
        node: &str,
        visit: u32,
        attempt: u32,
        failure: &Failure,
    ) -> Result<(), String> {
        if !self.resolve(node, visit, attempt)? || self.state.frozen() {
            return Ok(());
        }
        let (policy, _) = step_policy(self.def, node)?;
        let at = self.at;
        let cursor = self.cursor(node, visit)?;
        cursor.failure = Some(failure.clone());
        match settle(policy, failure, attempt, cursor.first_scheduled, at) {
            None => {
                cursor.stage = Stage::Backoff {
                    failed: attempt,
                    timer: None,
                };
                Ok(())
            }
            Some(last) => self.give_up(node, visit, last),
        }
    }

    pub(super) fn give_up(
        &mut self,
        node: &str,
        visit: u32,
        failure: Failure,
    ) -> Result<(), String> {
        let (_, on_error) = step_policy(self.def, node)?;
        if on_error.is_some() {
            self.cursor(node, visit)?.stage = Stage::Failed { failure };
            return Ok(());
        }
        let message = format!("step {node} failed: {}", failure.message);
        self.state
            .end(Ending::Failed(Failure { message, ..failure }));
        Ok(())
    }

    fn resolve(&mut self, node: &str, visit: u32, attempt: u32) -> Result<bool, String> {
        let open = |held: &&mut Attempt| {
            held.node == node && held.visit == visit && held.attempt == attempt && !held.resolved
        };
        let Some(held) = self.state.attempts.iter_mut().find(open) else {
            return Err(format!(
                "step {node} (visit {visit}) reports attempt {attempt}, which was never scheduled or already reported"
            ));
        };
        held.resolved = true;
        let running = |stage: &Stage| matches!(stage, Stage::Running { attempt: held, .. } if *held == attempt);
        let live = self
            .state
            .cursors
            .iter()
            .any(|cursor| cursor.is(node, visit) && running(&cursor.stage));
        Ok(live)
    }
}
