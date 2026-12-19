use super::Session;
use crate::engine::Engine;
use runtime::{Outcome, held};
use sdk::hook::{Ending, Event};
use sdk::{Message, Refusal};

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
}

pub(super) fn ended(
    engine: &Engine,
    messages: &[Message],
    opened: &Opened,
    result: &Result<Outcome, Refusal>,
) {
    let outcome = match result {
        Ok(outcome) if outcome.cancelled => Ending::Cancelled,
        Ok(outcome) => Ending::Answered(&outcome.text),
        Err(refusal) => Ending::Failed(&refusal.message),
    };
    let activity = *held(&engine.activity);
    let spend = held(engine.spend);
    let calls = spend
        .calls()
        .get(opened.calls..)
        .unwrap_or_default()
        .to_vec();
    drop(spend);
    let event = Event::TurnEnd {
        outcome,
        began_ms: opened.at,
        asked: activity.asked,
        first_edit_ms: activity.first_edit,
        calls: &calls,
    };
    engine.fire(&engine.seat(messages), &event);
}
