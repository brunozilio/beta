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

fn captured(template: &str, text: &str) -> Option<Vec<String>> {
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
mod tests {
    use super::*;

    fn same(value: &str) -> String {
        value.to_string()
    }

    #[test]
    fn each_value_taken_from_the_text_goes_through_the_inner_translation() {
        let loud = |value: &str| value.to_uppercase();
        let said = refill(
            "cannot save: {}",
            "não salvou: {}",
            "cannot save: disk full",
            &loud,
        );
        assert_eq!(said.as_deref(), Some("não salvou: DISK FULL"));
    }

    #[test]
    fn a_text_built_from_a_template_is_translated_with_its_values() {
        let said = refill(
            "retrying in {}s ({} of {})",
            "tentando de novo em {}s ({} de {})",
            "retrying in 5s (2 of 3)",
            &same,
        );
        assert_eq!(said.as_deref(), Some("tentando de novo em 5s (2 de 3)"));
    }

    #[test]
    fn a_translation_may_put_the_values_in_another_order() {
        let said = refill("{} of {} done", "feito: {1} de {0}", "3 of 7 done", &same);
        assert_eq!(said.as_deref(), Some("feito: 7 de 3"));
    }

    #[test]
    fn a_text_that_does_not_follow_the_template_is_left_alone() {
        assert_eq!(
            refill("retrying in {}s", "x {}", "retrying soon", &same),
            None
        );
        assert_eq!(
            refill("retrying in {}s", "x {}", "retrying in s", &same),
            None
        );
        assert_eq!(refill("in {}s", "x {}", "in 5s and more", &same), None);
    }

    #[test]
    fn only_templates_with_enough_words_and_separated_holes_are_used() {
        assert!(usable("retrying in {}s"));
        assert!(!usable("{}: {}"));
        assert!(!usable("{}{} done"));
        assert!(!usable("plain text"));
    }
}
