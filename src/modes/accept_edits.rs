use sdk::{Attempt, Decision, Mode};

pub struct AcceptEdits;

impl Mode for AcceptEdits {
    fn name(&self) -> &'static str {
        "accept_edits"
    }

    fn footer(&self) -> &'static str {
        "⏵⏵ accept edits on"
    }

    fn decide(&self, attempt: &Attempt) -> Decision {
        if attempt.read_only || attempt.edits {
            Decision::Allow
        } else {
            Decision::Ask
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::testing::decide;

    #[test]
    fn reads_and_edits_are_allowed_and_other_calls_ask() {
        assert_eq!(decide(&AcceptEdits, true, false), Decision::Allow);
        assert_eq!(decide(&AcceptEdits, false, true), Decision::Allow);
        assert_eq!(decide(&AcceptEdits, false, false), Decision::Ask);
    }

    #[test]
    fn has_its_footer() {
        assert_eq!(AcceptEdits.footer(), "⏵⏵ accept edits on");
    }
}
