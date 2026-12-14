use super::lexer::{GLOB, LOOSE};
use sdk::ports::Files;

const MOST: usize = 256;

pub fn expand(files: &dyn Files, pattern: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    for part in pattern.split('/').filter(|part| !part.is_empty()) {
        let wanted: Vec<char> = part.chars().collect();
        let mut next = Vec::new();
        for base in &found {
            if !part.contains(LOOSE) {
                next.push(format!("{base}/{part}"));
                continue;
            }
            let folder = if base.is_empty() { "/" } else { base.as_str() };
            let inside = files.list(folder).unwrap_or_default();
            let names = inside
                .iter()
                .filter_map(|each| each.path.rsplit('/').next());
            let fitting = names.filter(|name| matched(&wanted, name));
            next.extend(fitting.map(|name| format!("{base}/{name}")));
        }
        next.truncate(MOST);
        found = next;
    }
    found
}

fn matched(pattern: &[char], name: &str) -> bool {
    let hidden = name.starts_with('.') && pattern.first() == Some(&GLOB);
    let name: Vec<char> = name.chars().collect();
    !hidden && fits(pattern, &name)
}

pub fn alike(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    fits(&pattern, &text)
}

fn fits(pattern: &[char], name: &[char]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((wild, rest)) if LOOSE.contains(wild) => {
            (0..=name.len()).any(|skipped| fits(rest, &name[skipped..]))
        }
        Some((letter, rest)) => name.first() == Some(letter) && fits(rest, &name[1..]),
    }
}

#[cfg(test)]
mod tests;
