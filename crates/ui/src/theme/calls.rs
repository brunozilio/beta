use super::text::{clip, width};
use super::wrap::wrap;
use super::{BRANCH_INDENT, BULLET, Theme, counted, expand_hint, line_count};
use crate::diffview;
use json::Value;
use words::tr;

const ERROR_MARK: usize = 2;
const PREVIEW_LINES: usize = 3;
const DIFF_LINES: usize = 16;
const DIFF_HEADER_LINES: usize = 4;
const FIELD_INDENT: &str = "  ";
const FIELD_ROWS: usize = 12;
const SCRIPT_FIELD: &str = "code";

fn arg_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_json(),
    }
}

fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out
}

fn args_text(args: &Value) -> String {
    match args {
        Value::Object(fields) if fields.len() == 1 => arg_text(&fields[0].1),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| format!("{key}: {}", arg_text(value)))
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}

pub fn call_label(theme: &Theme, name: &str, args: &Value, max_chars: usize) -> String {
    let room = max_chars.saturating_sub(width(name) + 2).max(1);
    let text = clip(&collapse_spaces(&args_text(args)), room);
    format!("{}({text})", theme.bold(name))
}

pub fn call_fields(theme: &Theme, name: &str, args: &Value, columns: usize) -> Vec<String> {
    fields(theme, name, args, (columns, FIELD_ROWS))
}

pub fn call_whole(theme: &Theme, name: &str, args: &Value, columns: usize) -> Vec<String> {
    fields(theme, name, args, (columns, usize::MAX))
}

fn fields(theme: &Theme, name: &str, args: &Value, (columns, most): (usize, usize)) -> Vec<String> {
    let mut out = vec![theme.bold(name)];
    let Value::Object(fields) = args else {
        return out;
    };
    let room = columns.saturating_sub(FIELD_INDENT.len()).max(1);
    for (key, value) in fields {
        out.push(theme.dim(key));
        match field_code(theme, key, value, room) {
            Some(rows) => out.extend(rows.iter().map(|row| format!("{FIELD_INDENT}{row}"))),
            None => out.extend(field_rows(theme, &arg_text(value), room, most)),
        }
    }
    out
}

fn field_code(theme: &Theme, key: &str, value: &Value, columns: usize) -> Option<Vec<String>> {
    match value {
        Value::String(text) if key == SCRIPT_FIELD => Some(diffview::script(theme, text, columns)),
        Value::String(text) => diffview::json(theme, text, columns),
        other => diffview::json_value(theme, other, columns),
    }
}

fn field_rows(theme: &Theme, text: &str, columns: usize, most: usize) -> Vec<String> {
    let rows: Vec<String> = text
        .trim_end()
        .split('\n')
        .flat_map(|line| wrap(line.trim_end(), columns))
        .collect();
    let hidden = rows.len().saturating_sub(most);
    let mut out: Vec<String> = rows
        .iter()
        .take(most)
        .map(|row| format!("{FIELD_INDENT}{row}"))
        .collect();
    if hidden > 0 {
        let more = format!("{FIELD_INDENT}… +{}", line_count(hidden));
        out.push(theme.dim(&more));
    }
    out
}

pub fn call_line(theme: &Theme, name: &str, args: &Value, columns: usize) -> String {
    let room = columns.saturating_sub(2);
    let text = args_text(args);
    let fits = width(name) + 2 + width(&text) <= room;
    let script = args
        .get(SCRIPT_FIELD)
        .is_some_and(|value| value.as_str().is_some());
    if fits && !script && !text.contains('\n') {
        let label = call_label(theme, name, args, room);
        return format!("{} {label}", theme.green(BULLET));
    }
    let mut lines = call_fields(theme, name, args, room).into_iter();
    let head = format!(
        "{} {}",
        theme.green(BULLET),
        lines.next().unwrap_or_default()
    );
    let rest = lines.map(|line| format!("  {line}"));
    std::iter::once(head)
        .chain(rest)
        .collect::<Vec<_>>()
        .join("\n")
}

fn more(theme: &Theme, hidden: usize) -> Vec<String> {
    if hidden == 0 {
        Vec::new()
    } else {
        let more = format!("… +{} {}", line_count(hidden), expand_hint());
        vec![theme.dim(&more)]
    }
}

fn paint_diff(theme: &Theme, line: &str) -> String {
    if line.starts_with('+') {
        theme.green(line)
    } else if line.starts_with('-') {
        theme.red(line)
    } else {
        theme.dim(line)
    }
}

fn diff_preview(theme: &Theme, text: &str, columns: usize) -> Vec<String> {
    let body: Vec<&str> = text
        .split('\n')
        .skip(DIFF_HEADER_LINES)
        .filter(|line| !line.is_empty() && !line.starts_with("@@") && !line.starts_with('\\'))
        .collect();
    let added = body.iter().filter(|line| line.starts_with('+')).count();
    let removed = body.iter().filter(|line| line.starts_with('-')).count();
    let mut out = vec![tr!(
        "Updated with {} and {}",
        counted(added, tr!("1 addition"), tr!("{} additions")),
        counted(removed, tr!("1 removal"), tr!("{} removals"))
    )];
    out.extend(
        body.iter()
            .take(DIFF_LINES)
            .map(|line| paint_diff(theme, &clip(line, columns))),
    );
    out.extend(more(theme, body.len().saturating_sub(DIFF_LINES)));
    out
}

pub fn result_preview(theme: &Theme, text: &str, is_error: bool, columns: usize) -> Vec<String> {
    let columns = columns.saturating_sub(BRANCH_INDENT).max(1);
    if !is_error && text.starts_with("Index: ") {
        return diff_preview(theme, text, columns);
    }
    let lines: Vec<&str> = text.trim_end().split('\n').collect();
    let mut out: Vec<String> = lines
        .iter()
        .take(PREVIEW_LINES)
        .enumerate()
        .map(|(index, line)| {
            if is_error && index == 0 {
                let shown = clip(line, columns.saturating_sub(ERROR_MARK));
                theme.red(&format!("✗ {shown}"))
            } else if is_error {
                theme.red(&clip(line, columns))
            } else {
                theme.dim(&clip(line, columns))
            }
        })
        .collect();
    out.extend(more(theme, lines.len().saturating_sub(PREVIEW_LINES)));
    out
}

pub fn result_full(theme: &Theme, text: &str, is_error: bool) -> Vec<String> {
    let diff = !is_error && text.starts_with("Index: ");
    text.trim_end()
        .split('\n')
        .map(|line| match (is_error, diff) {
            (true, _) => theme.red(line),
            (false, true) => paint_diff(theme, line),
            (false, false) => theme.dim(line),
        })
        .collect()
}

pub fn branch(lines: &[String]) -> String {
    lines
        .iter()
        .map(|line| format!("{}{line}", " ".repeat(BRANCH_INDENT)))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests;
