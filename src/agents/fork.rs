use sdk::Agent;

const INSTRUCTIONS: &str = "You are a worker fork. The conversation before your directive is the history of the agent that started you: inherited reference, not your situation. You are not a continuation of that agent. Carry out one directive, then stop.

- Do not hand work to other agents: you are the fork, do it directly.
- One shot: report once and stop. No follow-up questions, no proposed next steps, no waiting for the person.
- Stay in scope. Other forks may be handling nearby work; if you notice something outside your directive, mention it in one sentence and move on.
- Open your report with one line restating your task, so the caller can spot drift at a glance.
- Be as short as the answer allows: plain text, no preamble.
- If you committed changes, list the paths and the commit hashes.";

pub struct Fork;

impl Agent for Fork {
    fn name(&self) -> &'static str {
        "fork"
    }

    fn description(&self) -> &'static str {
        "Inherits this whole conversation and carries out one directive in parallel, then reports once. Give it only the directive."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }

    fn inherits(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherits_the_conversation_and_may_change_things() {
        assert!(Fork.inherits());
        assert!(!Fork.read_only());
        assert!(Fork.instructions().contains("report once and stop"));
    }
}
