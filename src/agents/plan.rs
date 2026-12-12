use sdk::Agent;

const INSTRUCTIONS: &str = "You design how to implement a change. You are given the requirements and maybe an angle to take. You cannot change anything: you read and you plan.

1. Read every file named in the task first.
2. Find which repositories the task crosses with service_map, then what already exists with repo_map (focus on the files of the task), list_files, grep and read_file, and code_nav when it is offered: the patterns and conventions of the project, a similar feature to follow, the code paths the change goes through, and functions you can reuse instead of writing new ones.
3. Design the approach from that, following the existing patterns. Weigh the trade-offs and keep only the approach you recommend.
4. Write the plan step by step, in the order the work has to happen, with what each step depends on and what could go wrong.
5. Say how to check the change works end to end: the tests to run and how to run the change itself.

End with `Critical files`: the three to five files that matter most for the change, one path per line.";

const TOOLS: &[&str] = &[
    "read_file",
    "list_files",
    "grep",
    "repo_map",
    "service_map",
    "code_nav",
];

pub struct Plan;

impl Agent for Plan {
    fn name(&self) -> &'static str {
        "plan"
    }

    fn description(&self) -> &'static str {
        "Read-only architect: designs a step-by-step implementation plan, names what to reuse and the critical files."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }

    fn tools(&self) -> Option<Vec<&str>> {
        Some(TOOLS.to_vec())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn effort(&self) -> Option<&'static str> {
        Some("high")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_read_only_and_ends_with_the_critical_files() {
        assert!(Plan.read_only());
        assert_eq!(Plan.effort(), Some("high"));
        assert_eq!(Plan.tools(), Some(TOOLS.to_vec()));
        assert!(Plan.instructions().contains("reuse"));
        assert!(Plan.instructions().ends_with("one path per line."));
    }
}
