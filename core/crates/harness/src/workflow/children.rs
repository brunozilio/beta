use crate::workflow::call::Call;
use crate::workflow::carry::carried;
use crate::workflow::flow::Flow;
use crate::workflow::notes;
use crate::workflow::trace::Spanned;
use runtime::workflow::ChildRun;
use sdk::workflow::{Event, Failure, Outcome};

pub(crate) const MAX_DEPTH: u32 = 32;

impl Flow<'_> {
    pub(crate) fn child(&mut self, child: &ChildRun) -> Result<Option<Event>, String> {
        if self.depth + 1 >= MAX_DEPTH {
            let failure = Failure {
                message: notes::too_deep(&child.run, MAX_DEPTH),
                fatal: true,
                kind: notes::DEPTH.to_string(),
            };
            return Ok(Some(child.finish(Err(failure))));
        }
        let begin = Call::Child {
            workflow: child.workflow.clone(),
            version: child.version,
            input: child.input.clone(),
        };
        let parent = self.span.as_ref().map(Spanned::parent);
        self.host.carrying.claim_waiting(&child.run);
        let outcome = carried(
            self.host,
            &child.run,
            begin,
            self.depth + 1,
            parent.as_ref(),
        )?;
        Ok(match outcome {
            Outcome::Completed(output) => Some(child.finish(Ok(output))),
            Outcome::Failed(failure) => Some(child.finish(Err(failure))),
            Outcome::Cancelled => {
                let failure =
                    Failure::of_kind(notes::CANCELLED, notes::child_cancelled(&child.run));
                Some(child.finish(Err(failure)))
            }
            Outcome::Parked { wake, .. } => {
                self.wakes.extend(wake);
                None
            }
        })
    }

    pub(crate) fn abandon(&mut self, run: &str) -> Result<(), String> {
        let entries = self.host.journal.read(run)?;
        if entries.is_empty() || entries.iter().any(|entry| entry.event.ends()) {
            return Ok(());
        }
        let cancel = Event::CancelRequested {
            reason: Some(notes::ABANDONED.to_string()),
        };
        let parent = self.span.as_ref().map(Spanned::parent);
        let depth = self.depth + 1;
        let cancel = crate::workflow::carry::record(self.host, run, &cancel);
        cancel?;
        self.host.carrying.claim_waiting(run);
        let outcome = carried(self.host, run, Call::Cancel, depth, parent.as_ref())?;
        if let Outcome::Parked { wake, .. } = outcome {
            self.wakes.extend(wake);
        }
        Ok(())
    }
}
