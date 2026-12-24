pub mod lexer;
mod missing;

use lexer::{Token, joined};
pub use missing::missing;

const PREFIXES: [&str; 17] = [
    "{", "then", "do", "else", "elif", "if", "while", "until", "!", "time", "command", "builtin",
    "exec", "sudo", "env", "nohup", "nice",
];
const SEARCHERS: [&str; 13] = [
    "grep", "egrep", "fgrep", "zgrep", "rg", "ag", "ack", "pgrep", "which", "type", "find", "fd",
    "locate",
];
const COMPARERS: [&str; 3] = ["diff", "cmp", "colordiff"];
const TESTS: [&str; 3] = ["test", "[", "[["];
const COMPARED: [&str; 3] = ["diff", "diff-index", "diff-files"];
const CLOSERS: [&str; 2] = ["done", "}"];
const TURNS: [&str; 4] = ["!", "if", "while", "until"];
const COMPLAINTS: [&str; 5] = [
    "No such file",
    "not found",
    "ermission denied",
    "Is a directory",
    "CONFLICT",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quiet {
    Nothing,
    Differs,
    Untrue,
}

fn assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

pub fn program(words: &[String]) -> Option<(&str, &[String])> {
    let named = |word: &String| !PREFIXES.contains(&word.as_str()) && !assignment(word);
    let at = words.iter().position(named)?;
    Some((base(&words[at]), &words[at + 1..]))
}

pub fn base(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

pub fn verb(rest: &[String]) -> Option<&str> {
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

struct Last {
    words: Vec<String>,
    before: String,
    strict: bool,
}

fn strict(words: &[String]) -> bool {
    let set = words.first().is_some_and(|word| word == "set");
    let flag =
        |word: &String| word.starts_with('-') && !word.starts_with("--") && word.contains('e');
    set && words[1..]
        .iter()
        .any(|word| flag(word) || matches!(word.as_str(), "errexit" | "pipefail"))
}

pub fn steps(command: &str) -> Vec<(String, Vec<String>)> {
    let (tokens, joins) = joined(command);
    let mut joins = joins.into_iter();
    let mut all: Vec<(String, Vec<String>)> = vec![Default::default()];
    let mut target = false;
    for token in tokens {
        match token {
            Token::Word(_) if std::mem::take(&mut target) => {}
            Token::Word(word) => {
                if let Some((_, words)) = all.last_mut() {
                    words.push(word);
                }
            }
            Token::Break => {
                let by = joins.next().unwrap_or(';');
                match all.last_mut() {
                    Some((before, words)) if words.is_empty() => before.push(by),
                    _ => all.push((by.to_string(), Vec::new())),
                }
            }
            Token::ReadFrom | Token::NotRead => target = true,
        }
    }
    all
}

fn last(command: &str) -> Option<Last> {
    let mut all = steps(command);
    let after = all.pop_if(|(_, words)| words.is_empty());
    if after.is_some_and(|(by, _)| by.contains([')', '`'])) {
        return None;
    }
    while all
        .last()
        .is_some_and(|(_, words)| matches!(&words[..], [word] if CLOSERS.contains(&word.as_str())))
    {
        all.pop();
    }
    let strict = all.iter().any(|(_, words)| strict(words));
    let (before, words) = all.pop()?;
    Some(Last {
        words,
        before,
        strict,
    })
}

fn kind(words: &[String]) -> Option<(Quiet, &str)> {
    if TURNS.contains(&words.first()?.as_str()) {
        return None;
    }
    let looked = |pair: &[String]| pair[0] == "command" && matches!(pair[1].as_str(), "-v" | "-V");
    if words.windows(2).any(looked) {
        return Some((Quiet::Nothing, "command"));
    }
    let (name, rest) = program(words)?;
    let found = match name {
        name if SEARCHERS.contains(&name) => Quiet::Nothing,
        name if COMPARERS.contains(&name) => Quiet::Differs,
        name if TESTS.contains(&name) => Quiet::Untrue,
        "git" if verb(rest) == Some("grep") => Quiet::Nothing,
        "git" if verb(rest).is_some_and(|verb| COMPARED.contains(&verb)) => Quiet::Differs,
        _ => return None,
    };
    Some((found, name))
}

pub fn quiet(command: &str, printed: &str, wrong: fn(&str) -> bool) -> Option<Quiet> {
    let last = last(command)?;
    let (found, name) = kind(&last.words)?;
    let own = [format!("{name}: "), format!("fatal: {name}")];
    let complained = |line: &str| own.iter().any(|lead| line.starts_with(lead));
    if printed.lines().any(complained) || last.before.ends_with(['(', ')', '`']) {
        return None;
    }
    let unsure = last.strict || last.before.ends_with("&&");
    let bad =
        |line: &str| wrong(line) || COMPLAINTS.iter().any(|complaint| line.contains(complaint));
    (!unsure || !printed.lines().any(bad)).then_some(found)
}

#[cfg(test)]
mod tests;
