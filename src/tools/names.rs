const RENAMED: [(&str, &str); 29] = [
    ("read_file", "Read"),
    ("write_file", "Write"),
    ("edit_file", "Edit"),
    ("Glob", "Glob"),
    ("grep", "Grep"),
    ("repo_map", "RepoMap"),
    ("service_map", "ServiceMap"),
    ("bash", "Bash"),
    ("Bash", "Bash"),
    ("bash_output", "TaskOutput"),
    ("bash_kill", "TaskStop"),
    ("ask_user", "AskUserQuestion"),
    ("ExitPlanMode", "ExitPlanMode"),
    ("todo_write", "TodoWrite"),
    ("monitor", "Monitor"),
    ("run_command", "RunSlashCommand"),
    ("connector_get", "ConnectorGet"),
    ("connector_post", "ConnectorPost"),
    ("connector_call", "ConnectorCall"),
    ("connector_attach", "ConnectorAttach"),
    ("code_nav", "LSP"),
    ("code", "REPL"),
    ("agent", "Agent"),
    ("send_message", "SendMessage"),
    ("list_agents", "ListAgents"),
    ("skill", "Skill"),
    ("advisor", "Advisor"),
    ("LS", "Glob"),
    ("MultiEdit", "Edit"),
];

pub fn current(name: &str) -> &str {
    let found = RENAMED.iter().find(|(old, _)| *old == name);
    found.map_or(name, |(_, new)| new)
}

#[cfg(test)]
mod tests {
    use super::current;

    #[test]
    fn an_old_tool_name_reads_as_the_new_one_and_any_other_name_stays() {
        assert_eq!(current("read_file"), "Read");
        assert_eq!(current("Bash"), "Bash");
        assert_eq!(current("code_nav"), "LSP");
        assert_eq!(current("Read"), "Read");
        assert_eq!(current("mcp__jira__search"), "mcp__jira__search");
    }
}
