use crate::hooks::guardrails::plain::flags::abbreviates;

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
const WRITES: [&str; 2] = ["--output=", "--web"];
const ELSEWHERE: &str = "--endpoint-url";
const API_LONG: [&str; 5] = ["--method", "--field", "--raw-field", "--input", "--header"];
const API_SHORT: [char; 4] = ['X', 'f', 'F', 'H'];

fn api_reads(words: &[&str]) -> bool {
    !words.is_empty()
        && !words.iter().any(|word| match word.strip_prefix("--") {
            Some(_) => API_LONG.iter().any(|flag| word.starts_with(flag)),
            None => word.starts_with('-') && word.contains(API_SHORT),
        })
}

fn listed(table: &[(&str, &[&str])], group: &str, verb: &str) -> bool {
    table
        .iter()
        .any(|(name, verbs)| *name == group && verbs.contains(&verb))
}

pub fn reads_only(command: &str) -> bool {
    crate::hooks::guardrails::plain::reads(command)
}

pub fn reads_words(words: &[&str]) -> bool {
    let flagged = |word: &&str| {
        WRITES.iter().any(|flag| word.starts_with(flag)) || abbreviates(word, ELSEWHERE)
    };
    if words.iter().any(flagged) {
        return false;
    }
    match words {
        ["gh", "api", rest @ ..] => api_reads(rest),
        ["gh", group, verb, ..] => listed(&GH, group, verb),
        ["aws", group, verb, ..] => listed(&AWS, group, verb),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
