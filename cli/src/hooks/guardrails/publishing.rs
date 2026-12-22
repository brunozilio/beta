use super::commands::{all, base, runs};
use super::hooks::split;
use json::Value;
use sdk::Attempt;

const SHELLS: [&str; 2] = ["Bash", "Monitor"];
const CALL: &str = "ConnectorCall";
const POST: &str = "ConnectorPost";
const PUSHES: [&str; 2] = ["push", "send-pack"];
const NESTED: [&str; 3] = ["subtree", "lfs", "svn"];
const REQUESTS: [&str; 3] = ["create", "new", "merge"];
const VALUED: [&str; 3] = ["-R", "--repo", "--hostname"];
const METHODS: [&str; 2] = ["-X", "--method"];
const FIELDS: [&str; 5] = ["-f", "-F", "--field", "--raw-field", "--input"];
const TOOLS: [&str; 4] = [
    "create_pull_request",
    "merge_pull_request",
    "push_files",
    "create_or_update_file",
];
const MUTATIONS: [&str; 7] = [
    "createPullRequest",
    "mergePullRequest",
    "enablePullRequestAutoMerge",
    "createCommitOnBranch",
    "createRef",
    "updateRef",
    "mergeBranch",
];
const ASKED: &str =
    "this publishes work whose review has not ended. Accept only if you asked for this";

pub struct Publishing {
    reviewed: String,
}

fn endpoint(path: &str) -> bool {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let after = parts.iter().position(|part| *part == "repos");
    let after = after.and_then(|at| parts.get(at + 3..)).unwrap_or_default();
    matches!(
        after,
        ["pulls" | "merges"] | ["pulls", _, "merge"] | ["git", "refs", ..] | ["contents", _, ..]
    )
}

fn method(rest: &[String]) -> Option<String> {
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        if METHODS.contains(&word.as_str()) {
            return words.next().map(|given| given.to_uppercase());
        }
        let joined = METHODS.iter().find_map(|flag| word.strip_prefix(flag));
        if let Some(given) = joined {
            return Some(given.trim_start_matches('=').to_uppercase());
        }
    }
    None
}

fn asks_github(rest: &[String]) -> bool {
    let mutates = |word: &String| MUTATIONS.iter().any(|name| word.contains(name));
    if rest.iter().any(|word| word == "graphql") {
        return rest.iter().any(mutates);
    }
    let fills = |word: &String| FIELDS.iter().any(|flag| word.starts_with(flag));
    let writes = match method(rest) {
        Some(method) => method != "GET" && method != "HEAD",
        None => rest.iter().any(fills),
    };
    writes && rest.iter().any(|word| endpoint(word))
}

fn verbs(rest: &[String]) -> Vec<&str> {
    let mut found = Vec::new();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        if VALUED.contains(&word.as_str()) {
            words.next();
        } else if !word.starts_with('-') {
            found.push(word.as_str());
        }
    }
    found
}

fn pushes(rest: &[String]) -> bool {
    if rest.iter().any(|word| word == "--dry-run") {
        return false;
    }
    let (options, rest) = split(rest);
    let renamed = |word: &String| word.starts_with("alias.") && word.contains("push");
    let Some((verb, given)) = rest.split_first() else {
        return false;
    };
    let nested = NESTED.contains(&verb.as_str()) && given.iter().any(|word| word == "push");
    PUSHES.contains(&verb.as_str()) || nested || options.iter().any(renamed)
}

fn publishes(command: &str) -> bool {
    let sends = |(name, rest): (&str, &[String])| match base(name) {
        "git" => pushes(rest),
        "gh" => match verbs(rest).as_slice() {
            ["api", ..] => asks_github(rest),
            ["pr", verb, ..] => REQUESTS.contains(verb),
            _ => false,
        },
        _ => false,
    };
    let lines = all(command);
    lines.iter().any(|words| runs(words).into_iter().any(sends))
}

impl Publishing {
    pub fn new(reviewed: String) -> Publishing {
        Publishing { reviewed }
    }

    pub(super) fn confirm(&self, attempt: &Attempt) -> Option<String> {
        let given = |name: &str| attempt.args.get(name).and_then(Value::as_str);
        let sent = match attempt.tool {
            CALL => given("tool").is_some_and(|tool| TOOLS.contains(&tool)),
            POST => given("path").is_some_and(endpoint),
            tool if SHELLS.contains(&tool) => given("command").is_some_and(publishes),
            _ => false,
        };
        (sent && !attempt.files.exists(&self.reviewed)).then(|| ASKED.to_string())
    }
}

#[cfg(test)]
mod tests;
