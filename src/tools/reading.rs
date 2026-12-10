use crate::hooks::guardrails::secrets::lexer::{Token, tokens};

const GIT: [&str; 8] = [
    "log",
    "show",
    "diff",
    "status",
    "blame",
    "rev-parse",
    "ls-files",
    "grep",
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
mod tests {
    use super::reads_only;

    #[test]
    fn a_plain_command_that_only_reads_logs_metrics_deploys_or_history_reads_only() {
        for command in [
            "aws logs filter-log-events --log-group-name /ecs/pay-api --start-time 1700000000000 --filter-pattern \"ERROR\"",
            "aws logs start-query --log-group-name /ecs/pay-api --query-string 'fields @message'",
            "aws cloudwatch get-metric-data --metric-data-queries file://queries.json --output json",
            "aws ecs describe-services --cluster prod --services pay-api",
            "gh pr list --state merged --search \"merged:>=2026-12-01\"",
            "gh run view 123 --log",
            "git log --oneline -20",
            "git show 1a2b3c --stat",
            "aws logs start-query --log-group-name /ecs/pay-api --query-string 'fields @message | filter level = \"ERROR\"'",
            "aws logs filter-log-events --log-group-name /ecs/pay-api --filter-pattern '{ $.level = \"ERROR\" }'",
        ] {
            assert!(reads_only(command), "{command}");
        }
    }

    #[test]
    fn anything_that_could_change_reveal_a_secret_or_chain_another_command_does_not() {
        for command in [
            "aws secretsmanager get-secret-value --secret-id pay",
            "aws ssm get-parameter --name /pay/db --with-decryption",
            "aws ecs update-service --cluster prod --service pay-api",
            "aws ecs describe-task-definition --task-definition pay",
            "aws logs filter-log-events --endpoint-url http://example.com",
            "aws logs filter-log-events > out.txt",
            "git log; rm -rf .",
            "git log | sh",
            "git diff --output=src/main.rs",
            "git diff --output src/main.rs",
            "git push",
            "git log $(rm x)",
            "git log `rm x`",
            "git log\nrm -rf .",
            "git log && rm -rf .",
            "git log < /etc/passwd",
            "gh api repos/x/y/pulls -X POST",
            "gh pr merge 12",
            "gh pr view 12 --web",
            "rm -rf /",
            "",
        ] {
            assert!(!reads_only(command), "{command}");
        }
    }
}
