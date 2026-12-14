use super::Guard;
use crate::hooks::guardrails::testing::edit;
use crate::hooks::reminders::testing::{Bed, fired};
use sdk::hook::Event;
use sdk::{Attempt, Past};
use std::sync::Arc;

fn refused(_: &(), attempt: &Attempt, _: &[Past]) -> Result<(), String> {
    Err(format!("{} is not allowed here", attempt.tool))
}

fn worried(_: &(), attempt: &Attempt) -> Option<String> {
    Some(format!("{} writes a secret", attempt.tool))
}

#[test]
fn a_refusal_blocks_the_call_naming_the_guardrail() {
    let bed = Bed::default();
    let held = edit(&["/work/app/a.rs"]);
    let attempt = held.get();
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let hooks = [Guard::checking("plain", Arc::new(()), refused)];
    let said = fired(&hooks, &bed.ctx(), &event, false);
    assert_eq!(
        said.block.as_deref(),
        Some("blocked by the plain guardrail: Edit is not allowed here")
    );
}

#[test]
fn a_worry_asks_the_person_naming_the_guardrail_and_blocks_nothing() {
    let bed = Bed::default();
    let held = edit(&["/work/app/a.rs"]);
    let attempt = held.get();
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let hooks = [Guard::asking("careful", Arc::new(()), worried)];
    let said = fired(&hooks, &bed.ctx(), &event, true);
    assert_eq!(said.block, None);
    assert_eq!(
        said.confirm.as_deref(),
        Some("the careful guardrail asks: Edit writes a secret")
    );
}
