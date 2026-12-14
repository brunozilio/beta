use super::commands::all;
use super::secrets::lexer::{LOOSE, Token, tokens};

const MOVES: [&str; 4] = ["cd", "pushd", "popd", "chdir"];
const PREFIXES: [&str; 17] = [
    "{", "then", "do", "else", "elif", "if", "while", "until", "!", "time", "command", "builtin",
    "exec", "sudo", "env", "nohup", "nice",
];
const ENDS: [char; 4] = ['&', ';', '|', '\n'];
const UNKNOWN: [char; 3] = ['$', '`', '('];

fn assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

fn moves(words: &[String]) -> bool {
    let named = |word: &&String| !PREFIXES.contains(&word.as_str()) && !assignment(word);
    let program = words.iter().find(named);
    program.is_some_and(|word| MOVES.contains(&word.as_str()))
}

fn joined(command: &str) -> bool {
    let plain = command.replace("\\\n", " ");
    let Some(rest) = plain.trim_start().strip_prefix("cd") else {
        return false;
    };
    let at = rest.find(ENDS).unwrap_or(rest.len());
    let (target, after) = rest.split_at(at);
    let known = !target.contains(UNKNOWN) && target.trim() != "-";
    known && (after.is_empty() || (after.starts_with("&&") && !after.starts_with("&&&")))
}

pub fn strays(command: &str) -> bool {
    let commands = all(command);
    let count = commands.iter().filter(|words| moves(words)).count();
    let leads = commands
        .first()
        .is_some_and(|words| words.first().is_some_and(|word| word == "cd"));
    match (count, leads) {
        (0, _) => false,
        (1, true) => !joined(command),
        _ => true,
    }
}

pub fn named(command: &str) -> Vec<String> {
    let pathlike = |c: char| c.is_alphanumeric() || "_./~-+".contains(c) || LOOSE.contains(&c);
    let mut found = Vec::new();
    for token in tokens(command) {
        let Token::Word(word) = token else {
            continue;
        };
        for piece in word.split(|c: char| !pathlike(c)) {
            let known = piece.split(LOOSE).next().unwrap_or_default();
            if (known.contains('/') || known == "..") && !found.iter().any(|each| each == known) {
                found.push(known.to_string());
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
