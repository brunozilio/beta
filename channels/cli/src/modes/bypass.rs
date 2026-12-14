use super::Mode;
use sdk::{Attempt, Decision};

pub struct Bypass;

impl Mode for Bypass {
    fn name(&self) -> &'static str {
        "bypass"
    }

    fn footer(&self) -> &'static str {
        words::drawn!("⏵⏵ bypass permissions on")
    }
}

pub(super) fn judged(_attempt: &Attempt) -> Decision {
    Decision::Allow
}

#[cfg(test)]
mod tests;
