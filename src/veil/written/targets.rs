use super::Place;
use crate::hooks::guardrails::LOOSE;
use crate::hooks::guardrails::commands::{all, base, layers, program};
use crate::hooks::guardrails::secrets::lexer::{Token, tokens};

const DEVICES: &str = "/dev/";
const COPIERS: [&str; 4] = ["cp", "mv", "ln", "install"];
const EDITORS: [&str; 2] = ["sed", "perl"];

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

fn written_by(name: &str, rest: &[String]) -> Vec<String> {
    let plain: Vec<&String> = rest.iter().filter(|word| !word.starts_with('-')).collect();
    let all = || plain.iter().map(|word| (*word).clone()).collect();
    match name {
        "tee" => all(),
        "dd" => {
            let outputs = rest.iter().filter_map(|word| word.strip_prefix("of="));
            outputs.map(str::to_string).collect()
        }
        _ if COPIERS.contains(&name) => copied(&plain),
        _ if EDITORS.contains(&name) && in_place(rest) => all(),
        _ => Vec::new(),
    }
}

pub fn targets(command: &str, place: &Place) -> Vec<String> {
    let commands = all(command);
    let programs = commands.iter().filter_map(|words| program(words));
    let by = programs.flat_map(|(name, rest)| written_by(name, rest));
    let known = |word: &String| {
        let number = word.chars().all(|each| each.is_ascii_digit());
        !number && !word.contains(LOOSE)
    };
    let named = following(command, &Token::NotRead).into_iter().chain(by);
    let real = named.filter(known).map(|word| place.real(&word));
    real.filter(|path| !path.starts_with(DEVICES)).collect()
}
