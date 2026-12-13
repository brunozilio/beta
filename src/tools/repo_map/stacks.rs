use super::declarations::{Name, leading, method, named};

const KOTLIN_KINDS: [&str; 4] = ["class", "interface", "object", "fun"];
const KOTLIN_MODIFIERS: [&str; 24] = [
    "public",
    "private",
    "internal",
    "protected",
    "open",
    "abstract",
    "sealed",
    "data",
    "enum",
    "annotation",
    "inner",
    "value",
    "override",
    "suspend",
    "inline",
    "operator",
    "infix",
    "tailrec",
    "external",
    "final",
    "expect",
    "actual",
    "fun",
    "companion",
];
const GO_KINDS: [&str; 2] = ["func", "type"];
const CSHARP_TYPES: [&str; 6] = ["class", "interface", "enum", "record", "struct", "delegate"];
const CSHARP_MODIFIERS: [&str; 16] = [
    "public",
    "internal",
    "protected",
    "private",
    "static",
    "sealed",
    "abstract",
    "partial",
    "readonly",
    "unsafe",
    "new",
    "file",
    "ref",
    "virtual",
    "override",
    "async",
];

pub fn go(line: &str) -> Option<Name> {
    if line.starts_with(char::is_whitespace) {
        return None;
    }
    let code = line.trim();
    if code.starts_with("package ") {
        return Some(None);
    }
    let (kind, rest) = code.split_once(' ')?;
    if !GO_KINDS.contains(&kind) {
        return None;
    }
    let rest = rest.trim_start();
    let rest = match rest.strip_prefix('(') {
        Some(receiver) => receiver.split_once(')')?.1.trim_start(),
        None => rest,
    };
    named(leading(rest))
}

pub fn kotlin(line: &str) -> Option<Name> {
    let code = line.trim();
    if code.starts_with("package ") {
        return Some(None);
    }
    let words: Vec<&str> = code.split_whitespace().collect();
    let at = words.iter().position(|word| KOTLIN_KINDS.contains(word))?;
    if !words[..at]
        .iter()
        .all(|word| KOTLIN_MODIFIERS.contains(word))
    {
        return None;
    }
    let rest = words[at + 1..].join(" ");
    let rest = match rest.strip_prefix('<') {
        Some(generic) => generic.split_once('>')?.1.trim_start().to_string(),
        None => rest,
    };
    let head = match words[at] {
        "fun" => rest.split('(').next()?.rsplit('.').next()?,
        _ => rest.as_str(),
    };
    named(leading(head))
}

pub fn csharp(line: &str) -> Option<Name> {
    let code = line.trim();
    if code.starts_with('[') {
        return None;
    }
    if let Some(rest) = code.strip_prefix("namespace ") {
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '.')
            .collect();
        return (!name.is_empty()).then_some(None);
    }
    let words: Vec<&str> = code.split_whitespace().collect();
    let typed = words.iter().position(|word| CSHARP_TYPES.contains(word));
    if let Some(at) = typed.filter(|at| {
        words[..*at]
            .iter()
            .all(|word| CSHARP_MODIFIERS.contains(word))
    }) {
        {
            let next = words.get(at + 1)?;
            let next = if words[at] == "delegate" {
                words.get(at + 2).unwrap_or(next)
            } else {
                next
            };
            return named(leading(next));
        }
    }
    named(method(code))
}

#[cfg(test)]
mod tests;
