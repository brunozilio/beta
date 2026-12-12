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
        && !raw.contains(char::is_whitespace)
        && !raw.contains("://");
    valid.then(|| raw.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals_are_read_in_any_quote_with_escapes() {
        let line = r#"get("/orders/{id}", 'a\'b', `${API}/x`) // "unclosed"#;
        assert_eq!(literals(line), vec!["/orders/{id}", "a'b", "${API}/x"]);
        assert_eq!(
            after("@GetMapping(value = \"/x\")", "@GetMapping"),
            Some("/x".into())
        );
        assert_eq!(after("@GetMapping", "@GetMapping"), None);
    }

    #[test]
    fn every_way_to_name_a_path_parameter_becomes_a_star() {
        for raw in [
            "/orders/{id}",
            "/orders/:id",
            "/orders/<int:id>",
            "/orders/{id:int}",
            "orders/${id}",
            "/orders/%s/",
        ] {
            assert_eq!(normalize(raw), "/orders/*", "{raw}");
        }
        assert_eq!(
            normalize("http://orders-svc:8080/api/Orders?x=1"),
            "/api/orders"
        );
        assert_eq!(joined("/api/invoices", "{id}"), "/api/invoices/*");
        assert_eq!(joined("/api", "~/health"), "/health");
        assert_eq!(joined("", ""), "/");
    }

    #[test]
    fn a_call_path_needs_a_path_or_a_base_address_before_it() {
        assert_eq!(call_path("/customers/{id}"), Some("/customers/*".into()));
        assert_eq!(
            call_path("${ORDERS_URL}/orders/${id}"),
            Some("/orders/*".into())
        );
        assert_eq!(call_path("{base_url}/invoices"), Some("/invoices".into()));
        assert_eq!(
            call_path("http://billing:80/invoices"),
            Some("/invoices".into())
        );
        assert_eq!(call_path("${id}/orders"), None);
        assert_eq!(call_path("text/plain"), None);
        assert_eq!(call_path("/{id}"), None);
        assert_eq!(call_path("a b/c"), None);
        assert_eq!(
            host("https://Orders-Service:8080/x"),
            Some("orders-service".into())
        );
        assert_eq!(host("http://${HOST}/x"), None);
    }

    #[test]
    fn a_channel_is_a_short_name_never_a_path_or_an_address() {
        assert_eq!(channel(" order-created "), Some("order-created".into()));
        for raw in ["", "/x", "a b", "http://q", &"x".repeat(201)] {
            assert_eq!(channel(raw), None);
        }
    }
}
