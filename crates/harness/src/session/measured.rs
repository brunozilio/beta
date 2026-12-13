use super::Session;
use super::tallies::fingerprint;
use crate::engine::Activity;
use crate::metrics::{Ended, Stop, Turn, turn_json};
use runtime::{Outcome, held};
use sdk::Refusal;

pub(super) struct Opened {
    at: i64,
    calls: usize,
}

impl Session<'_> {
    pub(super) fn opened(&self) -> Opened {
        Opened {
            at: self.host.clock.now_ms(),
            calls: held(&self.spend).count(),
        }
    }

    pub(super) fn measured(
        &self,
        opened: &Opened,
        activity: Activity,
        result: &Result<Outcome, Refusal>,
    ) {
        let now = self.host.clock.now_ms();
        let since = |at: i64| u64::try_from(at.saturating_sub(opened.at)).unwrap_or(0);
        let spend = held(&self.spend);
        let turn = Turn {
            at: now,
            took: since(now),
            stop: self.stop(result),
            steps: spend.made(opened.calls, "main").len() as u64,
            asked: activity.asked,
            planned: activity.first_edit.map(since),
            cost: spend.since(opened.calls).cost,
            ended: self.messages.last().map(|last| Ended {
                messages: self.messages.len() as u64,
                last: fingerprint(last),
            }),
        };
        drop(spend);
        let _ = self.log().place(&self.id, &self.host.root);
        self.keep_folders();
        let _ = self.log().note(&self.id, &turn_json(&turn));
    }

    fn stop(&self, result: &Result<Outcome, Refusal>) -> Stop {
        match result {
            Err(_) => Stop::Error,
            Ok(outcome) if outcome.cancelled => Stop::Cancelled,
            Ok(outcome) if outcome.text == self.parts.prompts.turns => Stop::Limit,
            Ok(outcome) => Stop::said(&outcome.text),
        }
    }
}
