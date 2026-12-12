const RENAMED: [(&str, &str); 29] = [
    ("read_file", "Read"),
    ("write_file", "Write"),
    ("edit_file", "Edit"),
    ("list_files", "Glob"),
    ("grep", "Grep"),
    ("repo_map", "RepoMap"),
    ("service_map", "ServiceMap"),
    ("bash", "Bash"),
    ("bash_background", "Bash"),
    ("bash_output", "TaskOutput"),
    ("bash_kill", "TaskStop"),
    ("ask_user", "AskUserQuestion"),
    ("present_plan", "ExitPlanMode"),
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

pub fn renamed(name: &str) -> &str {
    let found = RENAMED.iter().find(|(old, _)| *old == name);
    found.map_or(name, |(_, new)| new)
}

#[cfg(test)]
mod tests;
