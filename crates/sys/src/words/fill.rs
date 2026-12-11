use std::fmt::Display;

pub(super) enum Piece<'a> {
    Text(&'a str),
    Hole(usize),
}

pub fn fill(template: &str, values: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len());
    for piece in pieces(template) {
        match piece {
            Piece::Text(text) => out.push_str(text),
            Piece::Hole(index) => {
                if let Some(value) = values.get(index) {
                    out.push_str(&value.to_string());
                }
            }
        }
    }
    out
}

pub(super) fn pieces(template: &str) -> Vec<Piece<'_>> {
    let mut found = Vec::new();
    let mut next = 0;
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        found.push(Piece::Text(&rest[..at]));
        let tail = &rest[at..];
        let (piece, width) = match hole(tail) {
            _ if tail.starts_with("{{") || tail.starts_with("}}") => (Piece::Text(&tail[..1]), 2),
            Some((Some(index), width)) => (Piece::Hole(index), width),
            Some((None, width)) => {
                next += 1;
                (Piece::Hole(next - 1), width)
            }
            None => (Piece::Text(&tail[..1]), 1),
        };
        found.push(piece);
        rest = &tail[width..];
    }
    found.push(Piece::Text(rest));
    found
}

fn hole(tail: &str) -> Option<(Option<usize>, usize)> {
    let inside = tail.strip_prefix('{')?;
    let end = inside.find('}')?;
    let digits = &inside[..end];
    if digits.is_empty() {
        return Some((None, 2));
    }
    let index = digits.parse().ok()?;
    Some((Some(index), end + 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(template: &str) -> Vec<usize> {
        let mut found: Vec<usize> = pieces(template)
            .into_iter()
            .filter_map(|piece| match piece {
                Piece::Hole(index) => Some(index),
                Piece::Text(_) => None,
            })
            .collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn empty_holes_take_the_values_in_order() {
        assert_eq!(
            fill("{} turned {}", &[&"Advisor", &"on"]),
            "Advisor turned on"
        );
    }

    #[test]
    fn numbered_holes_let_a_translation_change_the_order() {
        assert_eq!(
            fill("{1} de {0}", &[&"Bruno", &"sessão"]),
            "sessão de Bruno"
        );
    }

    #[test]
    fn doubled_braces_stay_as_braces_and_a_stray_one_is_kept() {
        assert_eq!(fill("{{x}} {} }", &[&3]), "{x} 3 }");
        assert_eq!(fill("{name}", &[&3]), "{name}");
    }

    #[test]
    fn a_missing_value_leaves_the_hole_empty() {
        assert_eq!(fill("a {} b {}", &[&1]), "a 1 b ");
    }

    #[test]
    fn placeholders_name_each_value_a_text_uses() {
        assert_eq!(placeholders("{} of {}"), vec![0, 1]);
        assert_eq!(placeholders("{1} de {0}"), vec![0, 1]);
        assert!(placeholders("{{none}}").is_empty());
    }

    #[test]
    fn a_translation_keeps_every_placeholder_of_its_english_text() {
        for (language, files) in crate::words::catalogs() {
            for (_, text) in files {
                for (english, translated) in crate::words::parse(text) {
                    assert_eq!(
                        placeholders(&english),
                        placeholders(&translated),
                        "{language}: {english:?} -> {translated:?}"
                    );
                }
            }
        }
    }
}
