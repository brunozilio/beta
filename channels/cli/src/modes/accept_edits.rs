use sdk::{Attempt, Decision, Mode};

pub struct AcceptEdits;

impl Mode for AcceptEdits {
    fn name(&self) -> &'static str {
        "accept_edits"
    }

    fn footer(&self) -> &'static str {
        sys::drawn!("⏵⏵ accept edits on")
    }

    fn decide(&self, _attempt: &Attempt) -> Decision {
        Decision::Ask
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
