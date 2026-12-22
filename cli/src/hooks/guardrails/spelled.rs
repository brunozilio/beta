use super::secrets::lexer::{ANY, BRACE, GLOB, LOOSE};

fn ends(rest: &[char], opens: char, closes: char) -> Option<usize> {
    let found = rest.first().filter(|first| **first == opens)?;
    let end = rest
        .iter()
        .position(|each| *each == closes || *each == '\n')?;
    (*found == opens && rest[end] == closes).then_some(end + 1)
}

fn named(rest: &[char]) -> usize {
    let part = |each: &&char| each.is_ascii_alphanumeric() || **each == '_';
    rest.iter().take_while(part).count()
}

fn loose(mark: char, rest: &[char]) -> Option<usize> {
    match (mark, rest.first()?) {
        (ANY, '$') => {
            let after = &rest[1..];
            let braced = ends(after, '{', '}');
            let width = braced.unwrap_or_else(|| named(after).max(1));
            Some(width + 1)
        }
        (GLOB, '*' | '?') => Some(1),
        (GLOB, _) => ends(rest, '[', ']'),
        (BRACE, _) => ends(rest, '{', '}'),
        _ => None,
    }
}

fn spelled(rest: &[char], word: &str) -> Option<String> {
    let mut at = 0;
    for letter in word.chars() {
        let left = &rest[at..];
        at += match LOOSE.contains(&letter) {
            true => loose(letter, left)?,
            false => (*left.first()? == letter).then_some(1)?,
        };
    }
    Some(rest[..at].iter().collect())
}

pub(super) fn every(command: &str, word: &str) -> Vec<String> {
    let whole: Vec<char> = command
        .chars()
        .filter(|each| !"\"'".contains(*each))
        .collect();
    let mut found: Vec<String> = Vec::new();
    for at in 0..whole.len() {
        if let Some(said) = spelled(&whole[at..], word)
            && !found.contains(&said)
        {
            found.push(said);
        }
    }
    found
}

pub(super) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            GLOB => out.push('*'),
            ANY => out.push_str("$…"),
            BRACE => out.push_str("{…}"),
            letter => out.push(letter),
        }
    }
    out
}

#[cfg(test)]
mod tests;
