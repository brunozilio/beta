use sdk::{Attempt, Decision, Mode};

pub struct Default;

impl Mode for Default {
    fn name(&self) -> &'static str {
        "default"
    }

    fn footer(&self) -> &'static str {
        sys::drawn!(
            "/ for commands · @ for agents · # for files · ! for shell · shift+tab for modes"
        )
    }

    fn decide(&self, attempt: &Attempt) -> Decision {
        if attempt.read_only {
            Decision::Allow
        } else {
            Decision::Ask
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::decide;

    #[test]
    fn reads_are_allowed_and_everything_else_asks() {
        assert_eq!(decide(&Default, true, false), Decision::Allow);
        assert_eq!(decide(&Default, false, true), Decision::Ask);
        assert_eq!(decide(&Default, false, false), Decision::Ask);
    }

    #[test]
    fn has_the_default_footer() {
        assert_eq!(
            Default.footer(),
            "/ for commands · @ for agents · # for files · ! for shell · shift+tab for modes"
        );
    }
}
