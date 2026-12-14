use sdk::{Attempt, Decision, Mode};

pub struct Default;

impl Mode for Default {
    fn name(&self) -> &'static str {
        "default"
    }

    fn footer(&self) -> &'static str {
        ""
    }

    fn decide(&self, _attempt: &Attempt) -> Decision {
        Decision::Ask
    }
}

pub(super) fn judged(attempt: &Attempt) -> Decision {
    if attempt.read_only {
        Decision::Allow
    } else {
        Decision::Ask
    }
}

#[cfg(test)]
mod tests;
