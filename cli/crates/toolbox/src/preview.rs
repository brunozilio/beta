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

fn opens(lower: &str, tag: &str) -> bool {
    let mut after = lower.split('<').skip(1);
    after.any(|rest| {
        let end = |next: char| !next.is_ascii_alphanumeric() && next != '-';
        rest.strip_prefix(tag)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(end))
    })
}

#[cfg(test)]
mod tests;
