use super::fill::{Piece, fill, pieces};
use std::fmt::Display;

const LEAST_LITERAL: usize = 4;

pub fn usable(template: &str) -> bool {
    let parts = solid(template);
    let holes = parts.iter().any(|piece| matches!(piece, Piece::Hole(_)));
    let adjacent = parts
        .windows(2)
        .any(|pair| matches!(pair, [Piece::Hole(_), Piece::Hole(_)]));
    holes && !adjacent && literal_length(template) >= LEAST_LITERAL
}

pub fn literal_length(template: &str) -> usize {
    pieces(template)
        .iter()
        .map(|piece| match piece {
            Piece::Text(text) => text.chars().count(),
            Piece::Hole(_) => 0,
        })
        .sum()
}

pub fn refill(
    english: &str,
    translated: &str,
    text: &str,
    inner: &dyn Fn(&str) -> String,
) -> Option<String> {
    let values: Vec<String> = captured(english, text)?
        .iter()
        .map(|value| inner(value))
        .collect();
    let shown: Vec<&dyn Display> = values.iter().map(|value| value as &dyn Display).collect();
    Some(fill(translated, &shown))
}

pub(super) fn captured(template: &str, text: &str) -> Option<Vec<String>> {
    let parts = solid(template);
    let mut values: Vec<(usize, String)> = Vec::new();
    let mut rest = text;
    let mut open: Option<usize> = None;
    for (at, piece) in parts.iter().enumerate() {
        match piece {
            Piece::Hole(index) => open = Some(*index),
            Piece::Text(literal) => {
                let last = at + 1 == parts.len();
                let start = match (open.take(), last) {
                    (None, _) => rest.strip_prefix(literal).map(|_| 0)?,
                    (Some(index), true) => {
                        let start = rest.strip_suffix(literal).map(str::len)?;
                        values.push((index, rest[..start].to_string()));
                        start
                    }
                    (Some(index), false) => {
                        let start = rest.find(literal)?;
                        values.push((index, rest[..start].to_string()));
                        start
                    }
                };
                rest = &rest[start + literal.len()..];
            }
        }
    }
    match open {
        Some(index) => values.push((index, rest.to_string())),
        None if !rest.is_empty() => return None,
        None => {}
    }
    if values.iter().any(|(_, value)| value.is_empty()) {
        return None;
    }
    values.sort_by_key(|(index, _)| *index);
    Some(values.into_iter().map(|(_, value)| value).collect())
}

fn solid(template: &str) -> Vec<Piece<'_>> {
    pieces(template)
        .into_iter()
        .filter(|piece| !matches!(piece, Piece::Text("")))
        .collect()
}

#[cfg(test)]
mod tests;
