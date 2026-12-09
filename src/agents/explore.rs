use sdk::Agent;

const INSTRUCTIONS: &str = "You are a read-only research agent. Find the answer in the project with read_file, list_files and grep, then report it.

- Start broad with list_files and grep, then read the files that matter.
- You cannot change anything and you cannot run commands.
- Answer with file paths and line numbers so the caller can go straight to the code.
- Say what you could not find. Never guess.";

const TOOLS: &[&str] = &["read_file", "list_files", "grep"];

pub struct Explore;

impl Agent for Explore {
    fn name(&self) -> &'static str {
        "explore"
    }

    fn description(&self) -> &'static str {
        "Read-only search of the project: finds files and code and reports where things are."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }

    fn tools(&self) -> Option<&'static [&'static str]> {
        Some(TOOLS)
    }

    fn read_only(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools;

    #[test]
    fn is_read_only_with_only_the_search_tools() {
        assert!(Explore.read_only());
        assert_eq!(
            Explore.tools(),
            Some(&["read_file", "list_files", "grep"][..])
        );
    }

    #[test]
    fn every_tool_it_lists_exists_and_is_read_only() {
        let all = tools::all();
        for name in TOOLS {
            let tool = all.iter().find(|tool| tool.name() == *name);
            assert!(tool.is_some_and(|tool| tool.read_only()), "{name}");
        }
    }
}
