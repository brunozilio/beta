use super::Mode;
use sdk::{Attempt, Decision};

pub struct AcceptEdits;

impl Mode for AcceptEdits {
    fn name(&self) -> &'static str {
        "accept_edits"
    }

    fn footer(&self) -> &'static str {
        words::drawn!("⏵⏵ accept edits on")
    }
}

pub(super) fn judged(attempt: &Attempt) -> Decision {
    if attempt.read_only || attempt.edits {
        Decision::Allow
    } else {
        Decision::Ask
    }
}

#[cfg(test)]
mod tests;
