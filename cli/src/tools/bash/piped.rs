const FILTERS: [&str; 14] = [
    "tail", "head", "grep", "sed", "awk", "cut", "sort", "uniq", "wc", "tee", "less", "more", "jq",
    "tr",
];
const CHECKS: [&str; 16] = [
    "test",
    "check",
    "build",
    "lint",
    "clippy",
    "tsc",
    "typecheck",
    "make",
    "pytest",
    "vitest",
    "jest",
    "mvn",
    "gradle",
    "compile",
    "vet",
    "cargo",
];
pub(super) const UNPIPED: &str = "This shell has no pipefail, so the exit status of this check piped into a filter is the filter's: a failed check still reads as success. Look for the failure in the output, or run the check alone (`cmd > out.log 2>&1; echo exit=$?`, then read the log) before you say it passed.";
const KEEPS_STATUS: [&str; 2] = ["pipefail", "PIPESTATUS"];

pub(super) fn masked(command: &str) -> bool {
    if KEEPS_STATUS.iter().any(|keep| command.contains(keep)) {
        return false;
    }
    let single = command.replace("||", " ");
    let stages: Vec<&str> = single.split('|').map(str::trim).collect();
    let [first, .., last] = stages.as_slice() else {
        return false;
    };
    let filter = last.split_whitespace().next().unwrap_or_default();
    FILTERS.contains(&filter) && CHECKS.iter().any(|check| first.contains(check))
}

#[cfg(test)]
mod tests;
