use super::Folder;
use crate::workflow::state::{Ending, Stage};
use json::Value;
use sdk::workflow::{Event, Failure, Outcome};

pub(super) fn after(event: &Event) -> Result<(), String> {
    match event {
        Event::SignalReceived { .. } | Event::CancelRequested { .. } => Ok(()),
        _ => Err(format!(
            "{} comes after the run ended; only late signals and cancels may follow the end",
            event.name()
        )),
    }
}

impl Folder<'_> {
    pub(super) fn cancel(&mut self) {
        self.state.cancel_requested = true;
        if !self.state.frozen() {
            self.state.end(Ending::Cancelled);
        }
    }

    pub(super) fn workflow_completed(&mut self, output: &Value) -> Result<(), String> {
        let def = self.def;
        let ends = |cursor: &crate::workflow::state::Cursor| {
            cursor.frames.is_empty()
                && cursor.stage == Stage::Done
                && def
                    .node(&cursor.node)
                    .is_some_and(|node| node.next.is_none())
        };
        let finished = match self.state.cursors.as_slice() {
            [only] if ends(only) && !self.state.frozen() => only.carry == *output,
            _ => false,
        };
        if !finished {
            return Err(
                "the run completes before its token reached the end, or with another output"
                    .to_string(),
            );
        }
        self.state.finished = Some(Outcome::Completed(output.clone()));
        Ok(())
    }

    pub(super) fn workflow_failed(&mut self, event: &Event) -> Result<(), String> {
        let Event::WorkflowFailed { failure } = event else {
            return Err("WorkflowFailed carries no failure".to_string());
        };
        if self.state.ending == Some(Ending::Cancelled) {
            return Err(
                "the run fails after it was cancelled; it should end with WorkflowCancelled"
                    .to_string(),
            );
        }
        self.compensated()?;
        self.state.finished = Some(Outcome::Failed(Failure::clone(failure)));
        Ok(())
    }

    pub(super) fn workflow_cancelled(&mut self) -> Result<(), String> {
        if self.state.ending != Some(Ending::Cancelled) {
            return Err(
                "the run is cancelled without a CancelRequested before it began to end".to_string(),
            );
        }
        self.compensated()?;
        self.state.finished = Some(Outcome::Cancelled);
        Ok(())
    }

    fn compensated(&self) -> Result<(), String> {
        if self.state.current().is_some() {
            return Err("the run ends before compensating every completed step".to_string());
        }
        Ok(())
    }
}
