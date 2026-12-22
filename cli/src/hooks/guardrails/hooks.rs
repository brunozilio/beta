use super::commands::{all, base};
use super::secrets::lexer::BRACE;
use json::Value;
use sdk::{Attempt, Past};

const RUN_TOOL: &str = "Bash";
const SKIP: &str = "--no-verify";
const SHORTEST: usize = "--no-v".len();
const ELSEWHERE: [&str; 3] = ["core.hookspath=", "include.", "includeif."];
const REDIRECTS: [&str; 2] = ["--config-env", "--exec-path="];
const CONFIGURED: &str = "GIT_CONFIG";
const MOVED: [&str; 3] = ["GIT_DIR=", "GIT_COMMON_DIR=", "GIT_EXEC_PATH="];
const HOOKED: [&str; 7] = [
    "commit",
    "push",
    "pull",
    "merge",
    "rebase",
    "am",
    "cherry-pick",
];

pub struct Hooks;

impl Hooks {
    pub(super) fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if attempt.tool != RUN_TOOL {
            return Ok(());
        }
        let Some(command) = attempt.args.get("command").and_then(Value::as_str) else {
            return Ok(());
        };
        if !all(command).iter().any(|words| skips(words)) {
            return Ok(());
        }
        Err(format!(
            "`{command}` skips the repository's git hooks, which run its own checks; run it without `--no-verify` (whole or shortened), `-n`, another `core.hooksPath`, `--config-env` or a `GIT_CONFIG_*`, `GIT_DIR` or `GIT_EXEC_PATH` variable, and fix what the hooks report. If they cannot pass for a reason outside the task, stop and tell the person, who may run the command themselves"
        ))
    }
}

fn skips(words: &[String]) -> bool {
    let moved = |word: &String| {
        word.starts_with(CONFIGURED) || MOVED.iter().any(|name| word.starts_with(name))
    };
    if words.iter().any(moved) {
        return true;
    }
    let Some(at) = words.iter().position(|word| base(word) == "git") else {
        return false;
    };
    let after = &words[at + 1..];
    let (options, rest) = split(after);
    let elsewhere = options.iter().any(|word| {
        let lower = word.to_lowercase();
        ELSEWHERE.iter().any(|key| lower.starts_with(key))
            || REDIRECTS.iter().any(|flag| word.starts_with(flag))
    });
    let Some((name, args)) = rest.split_first() else {
        return elsewhere;
    };
    elsewhere
        || after.iter().any(|word| word.contains(BRACE))
        || (HOOKED.contains(&name.as_str()) && args.iter().any(|word| skipping(word)))
        || (name == "commit" && commit_without_hooks(args))
        || (name == "am" && args.iter().any(|word| short_flags(word).contains('n')))
}

fn skipping(word: &str) -> bool {
    word.len() >= SHORTEST && SKIP.starts_with(word)
}

pub(super) fn split(after: &[String]) -> (&[String], &[String]) {
    let mut at = 0;
    while let Some(word) = after.get(at) {
        match word.as_str() {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--config-env" => at += 2,
            flag if flag.starts_with('-') => at += 1,
            _ => break,
        }
    }
    let at = at.min(after.len());
    (&after[..at], &after[at..])
}

fn commit_without_hooks(args: &[String]) -> bool {
    let mut value = false;
    for word in args {
        if std::mem::take(&mut value) {
            continue;
        }
        let flags = short_flags(word);
        if flags.contains('n') {
            return true;
        }
        let alone = word.len() == flags.len() + 1;
        value = (alone && flags.ends_with(VALUED)) || TAKES_VALUE.contains(&word.as_str());
    }
    false
}

const VALUED: [char; 5] = ['m', 'F', 'c', 'C', 't'];
const TAKES_VALUE: [&str; 6] = [
    "--message",
    "--file",
    "--author",
    "--date",
    "--template",
    "--reuse-message",
];

fn short_flags(word: &str) -> &str {
    match word.strip_prefix('-') {
        Some(flags) if !flags.starts_with('-') => {
            let end = flags.find(VALUED).map_or(flags.len(), |at| at + 1);
            &flags[..end]
        }
        _ => "",
    }
}

#[cfg(test)]
mod tests;
