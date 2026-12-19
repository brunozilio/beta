use super::{Folder, step_policy};
use crate::workflow::names::{overdue, overrun, retry_timer, sleep_timer, timeout_timer};
use crate::workflow::state::{Child, Ending, Received, Stage, Timer, set, unset};
use json::Value;
use sdk::workflow::{Cause, Failure, Kind};

impl Folder<'_> {
    pub(super) fn timer(
        &mut self,
        id: &str,
        node: &str,
        visit: u32,
        cause: Cause,
        at: i64,
    ) -> Result<(), String> {
        if !self.state.timer_ids.insert(id.to_string()) {
            return Err(format!("timer {id} is scheduled twice"));
        }
        if self.state.frozen() {
            self.undo_timer(id, node, visit, cause)?;
        } else {
            self.token_timer(id, node, visit, cause)?;
        }
        self.state.timers.push(Timer {
            id: id.to_string(),
            node: node.to_string(),
            visit,
            cause,
            at,
        });
        Ok(())
    }

    fn token_timer(
        &mut self,
        id: &str,
        node: &str,
        visit: u32,
        cause: Cause,
    ) -> Result<(), String> {
        let kind = self.def.node(node).map(|found| &found.kind);
        let cursor = self.cursor(node, visit)?;
        let next = match (&cursor.stage, cause, kind) {
            (
                Stage::Backoff {
                    failed,
                    timer: None,
                },
                Cause::Retry,
                _,
            ) if id == retry_timer(node, visit, *failed) => Stage::Backoff {
                failed: *failed,
                timer: Some(id.to_string()),
            },
            (Stage::Entered, Cause::Sleep, Some(Kind::Sleep { .. } | Kind::Until { .. }))
                if id == sleep_timer(node, visit) =>
            {
                Stage::Waiting {
                    timer: id.to_string(),
                }
            }
            (
                Stage::Entered,
                Cause::Timeout,
                Some(Kind::Signal {
                    timeout: Some(_), ..
                }),
            ) if id == timeout_timer(node, visit) => Stage::Waiting {
                timer: id.to_string(),
            },
            _ => {
                return Err(format!(
                    "timer {id} ({}) does not fit what {node} (visit {visit}) waits for",
                    cause.name()
                ));
            }
        };
        cursor.stage = next;
        Ok(())
    }

    pub(super) fn fired(&mut self, id: &str) -> Result<(), String> {
        let position = self.state.timers.iter().position(|timer| timer.id == id);
        let position = position.ok_or_else(|| format!("timer {id} fires but is not pending"))?;
        let timer = self.state.timers.remove(position);
        if self.state.frozen() {
            return self.undo_fired(&timer);
        }
        let kind = self.def.node(&timer.node).map(|found| &found.kind);
        let cursor = self.cursor(&timer.node, timer.visit)?;
        match (cursor.stage.clone(), kind) {
            (Stage::Waiting { .. }, Some(Kind::Signal { name, .. })) => {
                cursor.stage = Stage::Done;
                unset(&mut self.state.signals, name);
                Ok(())
            }
            (Stage::Waiting { .. }, _) => {
                cursor.stage = Stage::Done;
                Ok(())
            }
            (Stage::Backoff { failed, .. }, _) => self.retry_due(&timer, failed),
            _ => Err(format!(
                "timer {id} fires for a token that does not wait for it"
            )),
        }
    }

    fn retry_due(&mut self, timer: &Timer, failed: u32) -> Result<(), String> {
        let (policy, _) = step_policy(self.def, &timer.node)?;
        let at = self.at;
        let cursor = self.cursor(&timer.node, timer.visit)?;
        if overdue(policy, cursor.first_scheduled, at) {
            let failure = overrun(policy, cursor.failure.as_ref());
            return self.give_up(&timer.node, timer.visit, failure);
        }
        cursor.stage = Stage::Ready {
            attempt: failed.saturating_add(1),
        };
        Ok(())
    }

    pub(super) fn receive(&mut self, name: &str, payload: &Value) {
        self.state.received.push(Received {
            name: name.to_string(),
            payload: payload.clone(),
            at: self.at,
        });
    }

    pub(super) fn taken(&mut self, name: &str, node: &str, visit: u32) -> Result<(), String> {
        if self.state.frozen() {
            return Err(format!("signal {name} is taken after the run began to end"));
        }
        let waits = matches!(self.def.node(node).map(|found| &found.kind), Some(Kind::Signal { name: awaited, .. }) if awaited == name);
        let position = self
            .state
            .received
            .iter()
            .position(|held| held.name == name);
        let cursor = self.cursor(node, visit)?;
        let timer = match &cursor.stage {
            Stage::Entered => None,
            Stage::Waiting { timer } => Some(timer.clone()),
            _ => {
                return Err(format!(
                    "{node} (visit {visit}) is not waiting for signal {name}"
                ));
            }
        };
        let (true, Some(position)) = (waits, position) else {
            return Err(format!(
                "{node} (visit {visit}) takes signal {name}, which it does not wait for or which never came"
            ));
        };
        cursor.stage = Stage::Done;
        let received = self.state.received.remove(position);
        set(&mut self.state.signals, name, received.payload);
        self.state
            .timers
            .retain(|held| Some(&held.id) != timer.as_ref());
        Ok(())
    }

    pub(super) fn child(
        &mut self,
        node: &str,
        visit: u32,
        run: &str,
        workflow: &str,
        version: u32,
    ) -> Result<(), String> {
        let runs = matches!(self.def.node(node).map(|found| &found.kind), Some(Kind::Sub { workflow: named, version: wanted, .. }) if named == workflow && *wanted == version);
        if self.state.frozen() || !runs || self.state.children.iter().any(|held| held.run == run) {
            return Err(format!(
                "child run {run} of {node} does not fit the run: it is not the child that node starts, or it starts twice or after the run began to end"
            ));
        }
        let cursor = self.cursor(node, visit)?;
        if cursor.stage != Stage::Entered {
            return Err(format!(
                "{node} (visit {visit}) has already started its child"
            ));
        }
        cursor.stage = Stage::Child {
            run: run.to_string(),
        };
        self.state.children.push(Child {
            run: run.to_string(),
            node: node.to_string(),
            visit,
        });
        Ok(())
    }

    pub(super) fn child_finished(
        &mut self,
        node: &str,
        visit: u32,
        run: &str,
        result: &Result<Value, Failure>,
    ) -> Result<(), String> {
        let open = |held: &Child| held.run == run && held.node == node && held.visit == visit;
        let position = self.state.children.iter().position(open);
        let position = position.ok_or_else(|| {
            format!("child run {run} finishes but was not started or already finished")
        })?;
        self.state.children.remove(position);
        if !self.state.owns_child(run) {
            return Ok(());
        }
        let def = self.def;
        let cursor = self.cursor(node, visit)?;
        match result {
            Ok(output) => {
                cursor.stage = Stage::Done;
                cursor.carry = output.clone();
                set(&mut self.state.steps, node, output.clone());
            }
            Err(failure) => {
                let routed = def.node(node).and_then(|found| found.kind.on_error());
                if routed.is_some() {
                    cursor.stage = Stage::Failed {
                        failure: failure.clone(),
                    };
                    return Ok(());
                }
                let message = format!("child run {run} of {node} failed: {}", failure.message);
                let failure = Failure {
                    message,
                    ..failure.clone()
                };
                self.state.end(Ending::Failed(failure));
            }
        }
        Ok(())
    }
}
