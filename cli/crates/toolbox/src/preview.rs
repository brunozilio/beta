pub const LARGEST: usize = 200_000;
const REFUSED: [&str; 11] = [
    "script", "link", "meta", "base", "iframe", "frame", "object", "embed", "form", "portal",
    "noscript",
];
const LITERAL: [&str; 3] = ["style", "title", "textarea"];

pub fn checked(html: &str) -> Result<&str, String> {
    if html.trim().is_empty() {
        return Err("a preview is empty; write its HTML".to_string());
    }
    if html.len() > LARGEST {
        return Err(format!(
            "a preview has {} bytes, more than {LARGEST}; make it smaller",
            html.len()
        ));
    }
    let lower = html.to_ascii_lowercase();
    let found = REFUSED.iter().find(|tag| opens(&lower, tag));
    match found {
        Some(tag) => Err(format!(
            "a preview holds <{tag}>; keep to plain HTML with its CSS and SVG inside it, no script, no form and nothing from the network"
        )),
        None => Ok(html),
    }
}

pub fn without_meta(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut kept = String::with_capacity(html.len());
    let (mut from, mut at) = (0, 0);
    while let Some(found) = lower[at..].find('<') {
        let start = at + found;
        let tag = &lower[start + 1..];
        at = start + 1;
        if !tag.starts_with(|first: char| first.is_ascii_alphabetic()) {
            continue;
        }
        let Some(size) = closing(tag) else {
            break;
        };
        at += size;
        if names(tag, "meta") {
            kept.push_str(&html[from..start]);
            from = at;
        } else {
            at += literal(tag, &lower[at..]);
        }
    }
    kept.push_str(&html[from..]);
    kept
}

fn literal(tag: &str, after: &str) -> usize {
    let found = LITERAL.iter().find(|name| names(tag, name));
    found.map_or(0, |name| {
        after.find(&format!("</{name}")).unwrap_or(after.len())
    })
}

fn closing(tag: &str) -> Option<usize> {
    let mut quote = None;
    for (at, next) in tag.char_indices() {
        match quote {
            Some(open) if open == next => quote = None,
            Some(_) => {}
            None if next == '>' => return Some(at + 1),
            None if next == '<' => return None,
            None if matches!(next, '"' | '\'') => quote = Some(next),
            None => {}
        }
    }
    None
}

fn opens(lower: &str, tag: &str) -> bool {
    lower.split('<').skip(1).any(|rest| names(rest, tag))
}

fn names(rest: &str, tag: &str) -> bool {
    let end = |next: char| !next.is_ascii_alphanumeric() && next != '-';
    rest.strip_prefix(tag)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(end))
}

#[cfg(test)]
mod tests;
