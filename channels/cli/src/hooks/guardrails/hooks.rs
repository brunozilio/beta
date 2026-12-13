use super::secrets::lexer::{Token, tokens};
use json::Value;
use sdk::{Attempt, Guardrail, Past};

const RUN_TOOL: &str = "Bash";
const SKIP: &str = "--no-verify";
const HOOKS_PATH: &str = "core.hookspath=";
const HOOKED: [&str; 6] = ["commit", "push", "merge", "rebase", "am", "cherry-pick"];

pub struct Hooks;

impl Guardrail for Hooks {
    fn name(&self) -> &'static str {
        "hooks"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if attempt.tool != RUN_TOOL {
            return Ok(());
        }
        let Some(command) = attempt.args.get("command").and_then(Value::as_str) else {
            return Ok(());
        };
        if !commands(command).iter().any(|words| skips(words)) {
            return Ok(());
        }
        Err(format!(
            "`{command}` skips the repository's git hooks, which run its own checks; run it without `--no-verify`, `-n` or another `core.hooksPath`, and fix what the hooks report. If they cannot pass for a reason outside the task, stop and tell the person, who may run the command themselves"
        ))
    }
}

fn commands(command: &str) -> Vec<Vec<String>> {
    let mut all = vec![Vec::new()];
    for token in tokens(command) {
        match token {
            Token::Word(word) => all.last_mut().map_or((), |words| words.push(word)),
            _ => all.push(Vec::new()),
        }
    }
    all
}

fn skips(words: &[String]) -> bool {
    let Some(at) = words.iter().position(|word| word == "git") else {
        return false;
    };
    let (options, rest) = split(&words[at + 1..]);
    let elsewhere = options
        .iter()
        .any(|word| word.to_lowercase().starts_with(HOOKS_PATH));
    let Some((name, args)) = rest.split_first() else {
        return elsewhere;
    };
    elsewhere
        || (HOOKED.contains(&name.as_str()) && args.iter().any(|word| word == SKIP))
        || (name == "commit" && commit_without_hooks(args))
}

fn split(after: &[String]) -> (&[String], &[String]) {
    let mut at = 0;
    while let Some(word) = after.get(at) {
        match word.as_str() {
            "-C" | "-c" | "--git-dir" | "--work-tree" => at += 2,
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
