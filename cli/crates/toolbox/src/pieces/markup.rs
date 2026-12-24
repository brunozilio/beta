const NAMED: [&str; 5] = ["amp", "lt", "gt", "quot", "apos"];
const SKIPPED: [(&str, &str); 4] = [
    ("<!--", "-->"),
    ("<![CDATA[", "]]>"),
    ("<?", "?>"),
    ("<!", ">"),
];

fn entity(rest: &str) -> bool {
    let Some(name) = rest.split_once(';').map(|(name, _)| name) else {
        return false;
    };
    let numbered = name.strip_prefix('#').is_some_and(|digits| {
        let hex = digits.strip_prefix('x');
        let fine =
            |digits: &str, radix| !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix));
        hex.map_or_else(|| fine(digits, 10), |hex| fine(hex, 16))
    });
    numbered || NAMED.contains(&name)
}

fn plain(text: &str) -> Result<(), String> {
    match text.split('&').skip(1).all(entity) {
        true => Ok(()),
        false => Err(
            "has an & that is not XML; write &amp; and use numbers for other entities".to_string(),
        ),
    }
}

fn closes(rest: &str) -> Option<usize> {
    let mut quote = None;
    for (at, each) in rest.char_indices() {
        match quote {
            Some(open) if each == open => quote = None,
            Some(_) => {}
            None if matches!(each, '"' | '\'') => quote = Some(each),
            None if each == '>' => return Some(at),
            None => {}
        }
    }
    None
}

fn passed(rest: &str) -> Option<&str> {
    let (_, end) = SKIPPED.iter().find(|(start, _)| rest.starts_with(start))?;
    Some(rest.find(end).map_or("", |at| &rest[at + end.len()..]))
}

fn name(tag: &str) -> &str {
    tag.split(|each: char| each.is_whitespace() || each == '/')
        .next()
        .unwrap_or("")
}

fn sized(root: &str) -> bool {
    let sides = root.contains(" width=") && root.contains(" height=");
    root.contains("viewBox=") || sides
}

fn rooted(tag: &str) -> Result<(), String> {
    if name(tag) != "svg" || !tag.contains("http://www.w3.org/2000/svg") {
        return Err(
            "must be one svg element with xmlns=\"http://www.w3.org/2000/svg\"".to_string(),
        );
    }
    match sized(tag) {
        true => Ok(()),
        false => Err("has no viewBox; give it the size of the piece".to_string()),
    }
}

pub fn sound(given: &str) -> Result<(), String> {
    let mut open: Vec<&str> = Vec::new();
    let mut rest = given.trim_start_matches('\u{feff}');
    let mut seen = false;
    while let Some(at) = rest.find('<') {
        plain(&rest[..at])?;
        rest = &rest[at..];
        if let Some(after) = passed(rest) {
            rest = after;
            continue;
        }
        let end = closes(rest).ok_or("has a tag that never closes")?;
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        plain(tag)?;
        if let Some(closed) = tag.strip_prefix('/') {
            let before = open.pop().unwrap_or("");
            if before != closed.trim() {
                return Err(format!(
                    "is not well-formed XML: </{closed}> closes <{before}>"
                ));
            }
            continue;
        }
        if open.is_empty() {
            if seen {
                return Err("has more than one root element".to_string());
            }
            rooted(tag)?;
            seen = true;
        }
        if !tag.ends_with('/') {
            open.push(name(tag));
        }
    }
    match (seen, open.last()) {
        (true, None) => Ok(()),
        (false, _) => Err("holds no svg element".to_string()),
        (_, Some(left)) => Err(format!("is not well-formed XML: <{left}> is never closed")),
    }
}
