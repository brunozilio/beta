pub const LARGEST: usize = 200_000;
const REFUSED: [&str; 11] = [
    "script", "link", "meta", "base", "iframe", "frame", "object", "embed", "form", "portal",
    "noscript",
];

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
    let mut from = 0;
    for (at, _) in lower.match_indices('<') {
        if at < from || !names(&lower[at + 1..], "meta") {
            continue;
        }
        let Some(size) = closing(&lower[at..]) else {
            break;
        };
        kept.push_str(&html[from..at]);
        from = at + size;
    }
    kept.push_str(&html[from..]);
    kept
}

fn closing(tag: &str) -> Option<usize> {
    let mut quote = None;
    for (at, next) in tag.char_indices() {
        match quote {
            Some(open) if open == next => quote = None,
            Some(_) => {}
            None if next == '>' => return Some(at + 1),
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
