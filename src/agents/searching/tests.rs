use super::*;
use crate::tools;

const ENGINE: [&str; 3] = ["Skill", "WebFetch", "WebSearch"];
const WITHHELD: [&str; 9] = [
    "Agent",
    "SendMessage",
    "ListAgents",
    "ExitPlanMode",
    "Present",
    "Edit",
    "Write",
    "NotebookEdit",
    "REPL",
];

#[test]
fn every_tool_exists_and_none_edits_files_or_hands_work_to_another_agent() {
    let all = tools::with_configured();
    for name in TOOLS {
        let known = ENGINE.contains(name) || all.iter().any(|tool| tool.name() == *name);
        assert!(known, "{name}");
        assert!(!WITHHELD.contains(name), "{name}");
    }
    assert!(TOOLS.contains(&"Bash"));
}

#[test]
fn bash_is_kept_to_commands_that_read() {
    assert!(reading_bash!().contains("only for commands that read"));
    assert!(reading_bash!().contains("never redirect output into a file"));
}
