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
mod tests;
