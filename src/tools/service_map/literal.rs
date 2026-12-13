const QUOTES: [char; 3] = ['"', '\'', '`'];
const MAX_LITERAL: usize = 300;
const PLACEHOLDER_HINTS: [&str; 6] = ["url", "host", "base", "api", "endpoint", "address"];

pub fn literals(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        if !QUOTES.contains(&c) {
            continue;
        }
        let mut text = String::new();
        let mut closed = false;
        while let Some((_, next)) = chars.next() {
            match next {
                '\\' => {
                    if let Some((_, escaped)) = chars.next() {
                        text.push(escaped);
                    }
                }
                end if end == c => {
                    closed = true;
                    break;
                }
                other => text.push(other),
            }
        }
        if closed && text.len() <= MAX_LITERAL {
            found.push(text);
        }
    }
    found
}

pub fn after(line: &str, marker: &str) -> Option<String> {
    let at = line.find(marker)? + marker.len();
    literals(&line[at..]).into_iter().next()
}

fn placeholder(segment: &str) -> bool {
    let wrapped = |open: &str, close: char| segment.starts_with(open) && segment.ends_with(close);
    segment.is_empty()
        || segment == "*"
        || segment.starts_with(':')
        || wrapped("{", '}')
        || wrapped("${", '}')
        || wrapped("<", '>')
        || segment.starts_with('%')
        || segment.contains("${")
        || segment.contains('{')
}

fn hinted(segment: &str) -> bool {
    let lower = segment.to_ascii_lowercase();
    PLACEHOLDER_HINTS.iter().any(|hint| lower.contains(hint))
}

fn without_origin(raw: &str) -> &str {
    let raw = raw.split(['?', '#']).next().unwrap_or(raw);
    match raw.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("/", |at| &rest[at..]),
        None => raw,
    }
}

pub fn host(raw: &str) -> Option<String> {
    let (_, rest) = raw.split_once("://")?;
    let host = rest.split(['/', ':', '?']).next()?;
    (!host.is_empty() && !host.contains('$') && !host.contains('{'))
        .then(|| host.to_ascii_lowercase())
}

pub fn normalize(raw: &str) -> String {
    let segments: Vec<String> = without_origin(raw.trim())
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(|segment| match placeholder(segment) {
            true => "*".to_string(),
            false => segment.to_ascii_lowercase(),
        })
        .collect();
    format!("/{}", segments.join("/"))
}

pub fn joined(prefix: &str, route: &str) -> String {
    let route = route.trim();
    if route.starts_with("~/") {
        return normalize(&route[1..]);
    }
    normalize(&format!("{}/{}", prefix.trim_end_matches('/'), route))
}

pub fn call_path(raw: &str) -> Option<String> {
    based_path(raw, false)
}

pub fn bound_path(raw: &str) -> Option<String> {
    based_path(raw, true)
}

pub fn extended(code: &str, raw: &str, path: String) -> String {
    let joined = raw.ends_with('/')
        && code.find(raw).is_some_and(|at| {
            let rest = code[at + raw.len()..].get(1..).unwrap_or_default();
            rest.trim_start().starts_with('+')
        });
    match joined {
        true => format!("{}/*", path.trim_end_matches('/')),
        false => path,
    }
}

fn based_path(raw: &str, any_base: bool) -> Option<String> {
    let raw = raw.trim();
    if raw.contains(char::is_whitespace) || !raw.contains('/') {
        return None;
    }
    let first = raw.split('/').next().unwrap_or_default();
    let rest = match raw.split_once("://") {
        Some(_) => raw.to_string(),
        None if raw.starts_with('/') => raw.to_string(),
        None if placeholder(first) && (any_base || hinted(first)) => raw[first.len()..].to_string(),
        None => return None,
    };
    let path = normalize(&rest);
    path.split('/')
        .any(|segment| !segment.is_empty() && segment != "*")
        .then_some(path)
}

pub fn channel(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let valid = !raw.is_empty()
        && raw.len() <= 200
        && !raw.starts_with('/')
        && raw.contains(char::is_alphanumeric)
        && !hole(raw)
        && !raw.contains(char::is_whitespace)
        && !raw.contains("://");
    valid.then(|| raw.to_string())
}

fn hole(raw: &str) -> bool {
    raw.match_indices('{')
        .any(|(at, _)| !matches!(raw[..at].chars().next_back(), Some('$' | '#')))
}

#[cfg(test)]
mod tests;
