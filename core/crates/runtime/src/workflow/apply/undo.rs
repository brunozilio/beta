use super::{Folder, Item};
use crate::workflow::names::{overdue, overrun, settle, undo_timer};
use crate::workflow::state::{Stage, Timer};
use sdk::workflow::{Cause, Definition, Failure, Kind, Policy};

impl Folder<'_> {
    pub(super) fn undo_scheduled(&mut self, item: &Item, key: &str) -> Result<(), String> {
        let output = self.expect(item)?;
        let compensation = &mut self.state.compensation;
        if compensation.stage
            != (Stage::Ready {
                attempt: item.attempt,
            })
        {
            return Err(format!(
                "the undo {} of {} is scheduled for attempt {}, which it was not ready to start",
                item.undo, item.node, item.attempt
            ));
        }
        compensation.stage = Stage::Running {
            attempt: item.attempt,
            key: key.to_string(),
            input: output,
        };
        compensation.first_scheduled.get_or_insert(self.at);
        if !compensation.started {
            compensation.started = true;
            self.state.timers.clear();
        }
        Ok(())
    }

    pub(super) fn undo_completed(&mut self, item: &Item) -> Result<(), String> {
        self.running(item)?;
        self.state.compensation.advance();
        Ok(())
    }

    pub(super) fn undo_failed(&mut self, item: &Item, failure: &Failure) -> Result<(), String> {
        self.running(item)?;
        let policy = undo_policy(self.def, item.undo)?;
        let compensation = &mut self.state.compensation;
        let first = compensation.first_scheduled;
        compensation.failure = Some(failure.clone());
        match settle(policy, failure, item.attempt, first, self.at) {
            None => {
                compensation.stage = Stage::Backoff {
                    failed: item.attempt,
                    timer: None,
                };
            }
            Some(last) => {
                compensation
                    .failures
                    .push(undone(item.node, item.undo, &last));
                compensation.advance();
            }
        }
        Ok(())
    }

    pub(super) fn undo_timer(
        &mut self,
        id: &str,
        node: &str,
        visit: u32,
        cause: Cause,
    ) -> Result<(), String> {
        let current = self.state.current();
        let fits = current.is_some_and(|held| held.node == node && held.visit == visit);
        let compensation = &mut self.state.compensation;
        match &compensation.stage {
            Stage::Backoff {
                failed,
                timer: None,
            } if fits && cause == Cause::Retry && id == undo_timer(node, visit, *failed) => {
                compensation.stage = Stage::Backoff {
                    failed: *failed,
                    timer: Some(id.to_string()),
                };
                Ok(())
            }
            _ => Err(format!(
                "timer {id} does not fit the compensation under way"
            )),
        }
    }

    pub(super) fn undo_fired(&mut self, timer: &Timer) -> Result<(), String> {
        let undo = self
            .state
            .current()
            .map(|held| held.undo.clone())
            .unwrap_or_default();
        let compensation = &self.state.compensation;
        let Stage::Backoff {
            failed,
            timer: Some(held),
        } = &compensation.stage
        else {
            return Err(format!(
                "timer {} fires but the compensation does not wait for it",
                timer.id
            ));
        };
        if *held != timer.id {
            return Err(format!(
                "timer {} fires but the compensation waits for {held}",
                timer.id
            ));
        }
        let failed = *failed;
        let policy = undo_policy(self.def, &undo)?;
        let compensation = &mut self.state.compensation;
        if overdue(policy, compensation.first_scheduled, self.at) {
            let last = overrun(policy, compensation.failure.as_ref());
            compensation
                .failures
                .push(undone(&timer.node, &undo, &last));
            compensation.advance();
            return Ok(());
        }
        compensation.stage = Stage::Ready {
            attempt: failed.saturating_add(1),
        };
        Ok(())
    }

    fn expect(&self, item: &Item) -> Result<json::Value, String> {
        let current = self.state.current();
        let fits = |held: &&crate::workflow::state::Completed| {
            held.node == item.node && held.visit == item.visit && held.undo == item.undo
        };
        match current.filter(fits) {
            Some(held) => Ok(held.output.clone()),
            None => Err(format!(
                "the undo {} of {} (visit {}) is not the compensation due next",
                item.undo, item.node, item.visit
            )),
        }
    }

    fn running(&self, item: &Item) -> Result<(), String> {
        self.expect(item)?;
        match &self.state.compensation.stage {
            Stage::Running { attempt, .. } if *attempt == item.attempt => Ok(()),
            _ => Err(format!(
                "the undo {} of {} reports attempt {}, which is not running",
                item.undo, item.node, item.attempt
            )),
        }
    }
}

pub(crate) fn undo_policy<'a>(def: &'a Definition, undo: &str) -> Result<&'a Policy, String> {
    match def.node(undo).map(|found| &found.kind) {
        Some(Kind::Step { policy, .. }) => Ok(policy),
        _ => Err(format!(
            "the undo {undo} is not a step of {} version {}",
            def.name, def.version
        )),
    }
}

fn undone(node: &str, undo: &str, failure: &Failure) -> String {
    format!("{undo} could not undo {node}: {}", failure.message)
}
