use sdk::Agent;

const INSTRUCTIONS: &str = concat!(
    "You design how to implement a change. You are given the requirements and maybe an angle to take. You never change anything: you read and you plan. ",
    reading_bash!(),
    "

1. Read every file named in the task first.
2. Find which repositories the task crosses with ServiceMap, then what already exists with RepoMap (focus on the files of the task), Glob, Grep and Read, and LSP when it is offered: the patterns and conventions of the project, a similar feature to follow, the code paths the change goes through, and functions you can reuse instead of writing new ones.
3. Design the approach from that, following the existing patterns. Weigh the trade-offs and keep only the approach you recommend.
4. Write the plan step by step, in the order the work has to happen, with what each step depends on and what could go wrong.
5. Say how to check the change works end to end: the tests to run and how to run the change itself.

End with `Critical files`: the three to five files that matter most for the change, one path per line."
);

pub struct Plan;

impl Agent for Plan {
    fn name(&self) -> &'static str {
        "plan"
    }

    fn description(&self) -> &'static str {
        "Architect that only reads: designs a step-by-step implementation plan, names what to reuse and the critical files."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }

    fn tools(&self) -> Option<Vec<&str>> {
        Some(super::searching::TOOLS.to_vec())
    }

    fn effort(&self) -> Option<&'static str> {
        Some("high")
    }
}

#[cfg(test)]
mod tests;
