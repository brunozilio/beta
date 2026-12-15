use super::commands::{all, base, layers, program};
use super::secrets::lexer::{LOOSE, Token, tokens};

const EDITORS: [&str; 2] = ["sed", "perl"];
const RENAMERS: [&str; 3] = ["mv", "ln", "install"];

pub fn following(command: &str, mark: &Token) -> Vec<String> {
    let mut found = Vec::new();
    for layer in layers(command) {
        let mut wanted = false;
        for token in tokens(&layer) {
            match token {
                Token::Word(word) if std::mem::take(&mut wanted) => found.push(word),
                other => wanted = other == *mark,
            }
        }
    }
    found
}

pub fn plain(rest: &[String]) -> Vec<&String> {
    rest.iter().filter(|word| !word.starts_with('-')).collect()
}

fn copied(plain: &[&String]) -> Vec<String> {
    let Some((landing, sources)) = plain.split_last() else {
        return Vec::new();
    };
    let inside = sources
        .iter()
        .map(|source| format!("{landing}/{}", base(source.trim_end_matches('/'))));
    std::iter::once((*landing).clone()).chain(inside).collect()
}

fn in_place(rest: &[String]) -> bool {
    rest.iter().any(|word| match word.strip_prefix('-') {
        Some(long) if long.starts_with('-') => long.starts_with("-in-place"),
        Some(short) => short.contains('i'),
        None => false,
    })
}

fn written_by(name: &str, rest: &[String], renames: bool) -> Option<Vec<String>> {
    let plain = plain(rest);
    let all = || plain.iter().map(|word| (*word).clone()).collect();
    match name {
        "tee" => Some(all()),
        "dd" => {
            let outputs = rest.iter().filter_map(|word| word.strip_prefix("of="));
            Some(outputs.map(str::to_string).collect())
        }
        "cp" => Some(copied(&plain)),
        _ if renames && RENAMERS.contains(&name) => Some(copied(&plain)),
        _ if EDITORS.contains(&name) && in_place(rest) => Some(all()),
        _ => None,
    }
}

pub fn written(
    command: &str,
    renames: bool,
    other: fn(&str, &[String]) -> Vec<String>,
) -> Vec<String> {
    let commands = all(command);
    let programs = commands.iter().filter_map(|words| program(words));
    let by = programs.flat_map(|(name, rest)| {
        written_by(name, rest, renames).unwrap_or_else(|| other(name, rest))
    });
    let known = |word: &String| {
        let number = word.chars().all(|each| each.is_ascii_digit());
        !number && !word.contains(LOOSE)
    };
    let named = following(command, &Token::NotRead).into_iter().chain(by);
    named.filter(known).collect()
}

#[cfg(test)]
mod tests;
