use sdk::{Attempt, Decision, Mode};

pub struct Bypass;

impl Mode for Bypass {
    fn name(&self) -> &'static str {
        "bypass"
    }

    fn footer(&self) -> &'static str {
        "⏵⏵ bypass permissions on"
    }

    fn decide(&self, _attempt: &Attempt) -> Decision {
        Decision::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::testing::decide;

    #[test]
    fn everything_is_allowed() {
        assert_eq!(decide(&Bypass, true, false), Decision::Allow);
        assert_eq!(decide(&Bypass, false, true), Decision::Allow);
        assert_eq!(decide(&Bypass, false, false), Decision::Allow);
    }

    #[test]
    fn has_its_footer() {
        assert_eq!(Bypass.footer(), "⏵⏵ bypass permissions on");
    }
}
