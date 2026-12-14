use super::commands::{all, program};
use super::moves::pieces;
use super::secrets::lexer::{Token, tokens};
use super::workspace::resolve;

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
const GIT_OPAQUE: [&str; 4] = ["apply", "checkout", "restore", "stash"];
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

fn verb(rest: &[String]) -> Option<&str> {
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "-C" | "-c" => {
                words.next();
            }
            flag if flag.starts_with('-') => {}
            verb => return Some(verb),
        }
    }
    None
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
        let Some((name, rest)) = program(&words).filter(|(name, rest)| !harmless(name, rest))
        else {
            continue;
        };
        for word in rest {
            keep(word, SWEEPERS.contains(&name));
        }
    }
    found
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
            "git" => verb(rest).is_some_and(|verb| GIT_OPAQUE.contains(&verb)),
            _ => evaluates(name, rest),
        };
        hidden.then(|| words.join(" "))
    })
}

#[cfg(test)]
mod tests;
