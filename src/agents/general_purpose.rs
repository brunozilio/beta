use sdk::Agent;

const INSTRUCTIONS: &str = "You are a general-purpose agent handed one self-contained task. Do it completely with the tools you have.

- Read before you edit, and run the code or its tests after changing it.
- Keep to the task you were given; do not widen it.
- Finish with a short report: what you did, what you found, and anything that failed or is unverified. Never claim a result you did not see.";

pub struct GeneralPurpose;

impl Agent for GeneralPurpose {
    fn name(&self) -> &'static str {
        "general_purpose"
    }

    fn description(&self) -> &'static str {
        "Does a self-contained task end to end with every tool: research, edits and commands."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_every_tool_and_may_change_things() {
        assert_eq!(GeneralPurpose.tools(), None);
        assert!(!GeneralPurpose.read_only());
    }
}
