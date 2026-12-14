use super::Mode;
use sdk::{Attempt, Decision};

pub struct Default;

impl Mode for Default {
    fn name(&self) -> &'static str {
        "default"
    }

    fn footer(&self) -> &'static str {
        ""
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
