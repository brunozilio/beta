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
    let tags: Vec<&str> = lower.split('<').skip(1).collect();
    let opened = |tag: &&&str| tags.iter().any(|rest| names(rest, tag));
    match REFUSED.iter().find(opened) {
        Some(tag) => Err(format!(
            "a preview holds <{tag}>; keep to plain HTML with its CSS and SVG inside it, no script, no form and nothing from the network"
        )),
        None => Ok(html),
    }
}

pub fn without_meta(html: &str) -> String {
    cleaned(html, 0)
}

pub fn piece_without_meta(html: &str) -> String {
    cleaned(html, 1)
}

fn cleaned(html: &str, mut svg: usize) -> String {
    let lower = html.to_ascii_lowercase();
    let mut kept = String::with_capacity(html.len());
    let (mut from, mut at) = (0, 0);
    while let Some(found) = lower[at..].find('<') {
        let start = at + found;
        let tag = &lower[start + 1..];
        at = start + 1;
        if called(tag, "/svg") {
            svg = svg.saturating_sub(1);
        }
        let comment = tag.starts_with("!--");
        let size = if comment {
            tag[1..].find("-->").map(|end| end + 4)
        } else if svg > 0 && tag.starts_with("![cdata[") {
            tag.find("]]>").map(|end| end + 3)
        } else if tag.starts_with(|first: char| first.is_ascii_alphabetic()) {
            closing(tag)
        } else {
            continue;
        };
        let Some(size) = size else {
            break;
        };
        at += size;
        let empty = tag[..size].ends_with("/>");
        if called(tag, "meta") || (comment && opens(&tag[..size], "meta")) {
            kept.push_str(&html[from..start]);
            from = at;
        } else if called(tag, "svg") {
            svg += usize::from(!empty);
        } else if svg == 0 || !empty {
            at += literal(tag, &lower[at..]);
        }
    }
    kept.push_str(&html[from..]);
    kept
}

fn literal(tag: &str, after: &str) -> usize {
    let Some(name) = LITERAL.iter().find(|name| called(tag, name)) else {
        return 0;
    };
    let mut ends = after.match_indices("</");
    let end = ends.find(|(at, _)| called(&after[at + 2..], name));
    end.map_or(after.len(), |(at, _)| at)
}

fn called(rest: &str, name: &str) -> bool {
    let end = |next: char| next.is_ascii_whitespace() || matches!(next, '/' | '>');
    rest.strip_prefix(name)
        .is_some_and(|rest| rest.starts_with(end))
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
