use super::rows::hunk_rows;
use super::{Ctx, Hunk, TAB};
use crate::safe;
use crate::syntax;
use crate::theme::Theme;
use json::Value;

const SCRIPT: &str = "script.js";
const DATA: &str = "data.json";
const MARKUP: &str = "output.xml";
const JSON_STEP: usize = 2;

pub fn code(theme: &Theme, path: &str, text: &str, columns: usize) -> Vec<String> {
    let lines: Vec<(char, String)> = text
        .trim_end()
        .split('\n')
        .map(|line| (' ', line.replace('\t', TAB)))
        .collect();
    let ctx = Ctx {
        theme,
        lang: syntax::language(path),
        digits: lines.len().to_string().len(),
        columns: columns.max(1),
    };
    let hunk = Hunk {
        old: 1,
        new: 1,
        lines,
    };
    hunk_rows(&ctx, &hunk)
}

pub fn script(theme: &Theme, text: &str, columns: usize) -> Vec<String> {
    code(theme, SCRIPT, text, columns)
}

pub fn json(theme: &Theme, text: &str, columns: usize) -> Option<Vec<String>> {
    let trimmed = text.trim();
    if !trimmed.starts_with(['{', '[']) {
        return None;
    }
    let value = json::parse(trimmed).ok()?;
    json_value(theme, &value, columns)
}

pub fn json_value(theme: &Theme, value: &Value, columns: usize) -> Option<Vec<String>> {
    match value {
        Value::Object(_) | Value::Array(_) => {
            let laid = safe::text(&value.to_indented(JSON_STEP));
            Some(code(theme, DATA, &laid, columns))
        }
        _ => None,
    }
}

pub fn markup(theme: &Theme, text: &str, columns: usize) -> Option<Vec<String>> {
    let trimmed = text.trim();
    let name = opening(trimmed)?;
    let closed = trimmed.ends_with(&format!("</{name}>"));
    closed.then(|| code(theme, MARKUP, trimmed, columns))
}

fn opening(text: &str) -> Option<&str> {
    let rest = text.strip_prefix('<')?;
    let end = rest.find(['>', ' ', '\n'])?;
    let name = &rest[..end];
    let first = name.chars().next()?;
    let valid = first.is_ascii_alphabetic()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'));
    valid.then_some(name)
}

pub fn laid_out(theme: &Theme, text: &str, columns: usize) -> Option<Vec<String>> {
    json(theme, text, columns).or_else(|| markup(theme, text, columns))
}

#[cfg(test)]
mod tests;
