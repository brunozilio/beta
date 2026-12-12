use crate::hooks::guardrails::secrets::lexer::{Token, tokens};

const GIT: [&str; 8] = [
    "log",
    "show",
    "diff",
    "status",
    "blame",
    "rev-parse",
    "ls-files",
    "Grep",
];
const GH: [(&str, &[&str]); 4] = [
    ("pr", &["list", "view", "checks", "diff"]),
    ("run", &["list", "view"]),
    ("release", &["list", "view"]),
    ("issue", &["list", "view"]),
];
const AWS: [(&str, &[&str]); 4] = [
    (
        "logs",
        &[
            "filter-log-events",
            "get-log-events",
            "start-query",
            "get-query-results",
            "describe-log-groups",
            "describe-log-streams",
            "describe-queries",
        ],
    ),
    (
        "cloudwatch",
        &[
            "get-metric-data",
            "get-metric-statistics",
            "describe-alarms",
            "describe-alarm-history",
            "list-metrics",
        ],
    ),
    (
        "xray",
        &[
            "get-trace-summaries",
            "batch-get-traces",
            "get-service-graph",
        ],
    ),
    (
        "ecs",
        &[
            "describe-services",
            "describe-tasks",
            "list-services",
            "list-tasks",
        ],
    ),
];
const WRITES: [&str; 3] = ["--output=", "--endpoint-url", "--web"];

fn listed(table: &[(&str, &[&str])], group: &str, verb: &str) -> bool {
    table
        .iter()
        .any(|(name, verbs)| *name == group && verbs.contains(&verb))
}

pub fn reads_only(command: &str) -> bool {
    let mut owned = Vec::new();
    for token in tokens(command) {
        match token {
            Token::Word(word) => owned.push(word),
            _ => return false,
        }
    }
    let words: Vec<&str> = owned.iter().map(String::as_str).collect();
    let flagged = |word: &&str| WRITES.iter().any(|flag| word.starts_with(flag));
    if words.iter().any(flagged) {
        return false;
    }
    match words.as_slice() {
        ["git", verb, rest @ ..] => {
            GIT.contains(verb) && !rest.iter().any(|word| word.starts_with("--output"))
        }
        ["gh", group, verb, ..] => listed(&GH, group, verb),
        ["aws", group, verb, ..] => listed(&AWS, group, verb),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
