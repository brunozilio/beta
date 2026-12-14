use sdk::{Attempt, Decision, Mode};

pub struct Bypass;

impl Mode for Bypass {
    fn name(&self) -> &'static str {
        "bypass"
    }

    fn footer(&self) -> &'static str {
        sys::drawn!("⏵⏵ bypass permissions on")
    }

    fn decide(&self, _attempt: &Attempt) -> Decision {
        Decision::Ask
    }
}

pub(super) fn judged(_attempt: &Attempt) -> Decision {
    Decision::Allow
}

#[cfg(test)]
mod tests;
