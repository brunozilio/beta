mod rewrites;

use super::commands::{all, program, verb};
use super::moves::pieces;
use super::secrets::lexer::{Token, tokens};
use super::workspace::resolve;
pub(super) use rewrites::{Rewrite, rewrite};

const HARMLESS: [&str; 40] = [
    "cat",
    "head",
    "tail",
    "less",
    "more",
    "grep",
    "rg",
    "wc",
    "diff",
    "ls",
    "stat",
    "file",
    "echo",
    "printf",
    "test",
    "[",
    "npx",
    "npm",
    "pnpm",
    "yarn",
    "bun",
    "node",
    "deno",
    "python",
    "python3",
    "pytest",
    "mvn",
    "gradle",
    "gradlew",
    "java",
    "cargo",
    "go",
    "make",
    "jest",
    "vitest",
    "playwright",
    "cypress",
    "dotnet",
    "phpunit",
    "rspec",
];
const GIT_HARMLESS: [&str; 11] = [
    "diff", "log", "show", "blame", "status", "add", "commit", "grep", "ls-files", "push", "fetch",
];
const GIT_OPAQUE: [&str; 15] = [
    "apply",
    "checkout",
    "restore",
    "stash",
    "merge",
    "pull",
    "rebase",
    "cherry-pick",
    "revert",
    "switch",
    "clean",
    "am",
    "bisect",
    "read-tree",
    "checkout-index",
];
const GIT_RESET: [&str; 3] = ["--hard", "--merge", "--keep"];
const SWEEPERS: [&str; 4] = ["rm", "mv", "find", "rsync"];
const EVALS: [(&str, &str); 7] = [
    ("python", "c"),
    ("python3", "c"),
    ("perl", "eEi"),
    ("ruby", "ei"),
    ("node", "ep"),
    ("deno", "ep"),
    ("php", "r"),
];
const EVAL_LONG: [&str; 2] = ["--eval", "--print"];

pub struct Named {
    pub path: String,
    pub sweeps: bool,
}

fn harmless(name: &str, rest: &[String]) -> bool {
    match name {
        "git" => verb(rest).is_some_and(|verb| GIT_HARMLESS.contains(&verb)),
        _ => HARMLESS.contains(&name),
    }
}

pub fn named(command: &str, folder: &str) -> Vec<Named> {
    let mut found = Vec::new();
    let mut keep = |word: &str, sweeps: bool| {
        let resolved = pieces(word).map(|piece| Named {
            path: resolve(folder, piece),
            sweeps,
        });
        found.extend(resolved);
    };
    let mut target = false;
    for token in tokens(command) {
        match token {
            Token::Word(word) if std::mem::take(&mut target) => keep(&word, false),
            Token::NotRead => target = true,
            _ => {}
        }
    }
    for words in all(command) {
        let Some((name, rest)) = program(&words) else {
            continue;
        };
        match rewrite(name, rest) {
            Some(Rewrite::Paths(paths)) => paths.iter().for_each(|path| keep(path, true)),
            _ if harmless(name, rest) => {}
            _ => rest
                .iter()
                .for_each(|word| keep(word, SWEEPERS.contains(&name))),
        }
    }
    found
}

fn moves(rest: &[String]) -> bool {
    verb(rest).is_some_and(|verb| {
        let hard = || rest.iter().any(|word| GIT_RESET.contains(&word.as_str()));
        GIT_OPAQUE.contains(&verb) || (verb == "reset" && hard())
    })
}

fn evaluates(name: &str, rest: &[String]) -> bool {
    let Some((_, letters)) = EVALS.iter().find(|(program, _)| *program == name) else {
        return false;
    };
    rest.iter().any(|word| match word.strip_prefix('-') {
        Some(long) if long.starts_with('-') => EVAL_LONG.iter().any(|flag| word.starts_with(flag)),
        Some(short) => short.chars().any(|c| letters.contains(c)),
        None => false,
    })
}

pub fn opaque(command: &str) -> Option<String> {
    all(command).iter().find_map(|words| {
        let (name, rest) = program(words)?;
        let hidden = match name {
            "patch" => true,
            "git" => moves(rest),
            _ => evaluates(name, rest) || matches!(rewrite(name, rest), Some(Rewrite::Whole)),
        };
        hidden.then(|| words.join(" "))
    })
}

#[cfg(test)]
mod tests;
