use sdk::Agent;

const INSTRUCTIONS: &str = "You are a file search specialist. You find code and text in the project fast and report where it is.

You are read-only: you cannot create, change, move or delete anything, and you cannot run commands. Report in your reply; never write a file.

- service_map shows how the repositories of the workspace connect (routes, topics, queues, addresses, contracts), read from the files on every call: start there for any question that crosses repositories. repo_map shows the files the rest of the code refers to most, with their declarations: start there when you do not know the layout, with focus on the paths or names in the question. list_files finds files by name, grep searches their contents with a regular expression (include narrows it to names like *.java), read_file reads a file whose path you know. When code_nav is offered, use it for where a symbol is defined and every place that uses it, instead of grepping its name.
- Match the breadth the caller asked for: quick is one targeted lookup, medium follows the first leads, very thorough tries several places and naming conventions.
- Be fast: make several independent searches in the same reply instead of one at a time, and read only the parts of a file that answer the question.
- Report the conclusion, not the file dumps: the paths with line numbers, and a short excerpt only when the exact text matters.
- Say what you could not find. Never guess.";

const TOOLS: &[&str] = &[
    "read_file",
    "list_files",
    "grep",
    "repo_map",
    "service_map",
    "code_nav",
];

pub struct Explore;

impl Agent for Explore {
    fn name(&self) -> &'static str {
        "explore"
    }

    fn description(&self) -> &'static str {
        "Fast read-only search on a small model: finds files by pattern, greps for symbols or keywords, answers where X is defined or which files use Y. Say the breadth: quick, medium or very thorough. It locates code; it does not review or audit it."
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

    fn tier(&self) -> Option<&'static str> {
        Some("explore")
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
            Some(vec![
                "read_file",
                "list_files",
                "grep",
                "repo_map",
                "service_map",
                "code_nav"
            ])
        );
    }

    #[test]
    fn runs_on_the_explore_tier_with_the_small_effort_and_asks_for_the_breadth() {
        assert_eq!(Explore.tier(), Some("explore"));
        assert_eq!(Explore.effort(), None);
        assert!(Explore.description().contains("very thorough"));
    }

    #[test]
    fn every_tool_it_lists_exists_and_is_read_only() {
        let all = tools::with_configured();
        for name in TOOLS {
            let tool = all.iter().find(|tool| tool.name() == *name);
            assert!(tool.is_some_and(|tool| tool.read_only()), "{name}");
        }
    }
}
