use super::text::clip;
use super::wrap::wrap;
use super::{BRANCH_INDENT, BULLET, Theme, counted, expand_hint, line_count};
use crate::diffview;
use json::Value;
use sys::tr;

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
    let room = max_chars.saturating_sub(name.chars().count() + 2).max(1);
    let text = clip(&collapse_spaces(&args_text(args)), room);
    format!("{}({text})", theme.bold(name))
}

pub fn call_fields(theme: &Theme, name: &str, args: &Value, columns: usize) -> Vec<String> {
    let mut out = vec![theme.bold(name)];
    let Value::Object(fields) = args else {
        return out;
    };
    let room = columns.saturating_sub(FIELD_INDENT.len()).max(1);
    for (key, value) in fields {
        out.push(theme.dim(key));
        match field_code(theme, key, value, room) {
            Some(rows) => out.extend(rows.iter().map(|row| format!("{FIELD_INDENT}{row}"))),
            None => out.extend(field_rows(theme, &arg_text(value), room)),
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

fn field_rows(theme: &Theme, text: &str, columns: usize) -> Vec<String> {
    let rows: Vec<String> = text
        .trim_end()
        .split('\n')
        .flat_map(|line| wrap(line.trim_end(), columns))
        .collect();
    let hidden = rows.len().saturating_sub(FIELD_ROWS);
    let mut out: Vec<String> = rows
        .iter()
        .take(FIELD_ROWS)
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
    let fits = name.chars().count() + 2 + text.chars().count() <= room;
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
mod tests {
    use super::*;
    use crate::theme::{Level, width};

    fn plain() -> Theme {
        Theme::new(Level::Plain)
    }

    fn text(value: &str) -> Value {
        Value::String(value.to_string())
    }

    #[test]
    fn call_label_shows_a_single_argument_bare() {
        let args = Value::Object(vec![("path".to_string(), text("a.txt"))]);
        assert_eq!(call_label(&plain(), "Read", &args, 80), "Read(a.txt)");
    }

    #[test]
    fn call_label_names_several_arguments_and_collapses_spaces() {
        let args = Value::Object(vec![
            ("path".to_string(), text("a  b\n c")),
            ("offset".to_string(), Value::Number(2.0)),
        ]);
        assert_eq!(
            call_label(&plain(), "Read", &args, 80),
            "Read(path: a b c, offset: 2)"
        );
    }

    #[test]
    fn call_line_marks_the_call_with_a_bullet() {
        let args = Value::Object(vec![("path".to_string(), text("a.txt"))]);
        assert_eq!(
            call_line(&plain(), "read", &args, 80),
            format!("{BULLET} read(a.txt)")
        );
        assert_eq!(
            call_line(&plain(), "read", &args, 12),
            format!("{BULLET} read\n  path\n    a.txt")
        );
    }

    #[test]
    fn call_line_lists_fields_when_a_value_has_several_lines() {
        let args = Value::Object(vec![("command".to_string(), text("a\nb"))]);
        assert_eq!(
            call_line(&plain(), "Bash", &args, 80),
            format!("{BULLET} Bash\n  command\n    a\n    b")
        );
    }

    #[test]
    fn a_script_is_always_numbered_code_even_when_short() {
        let args = Value::Object(vec![("code".to_string(), text("log(1)"))]);
        assert_eq!(
            call_line(&plain(), "REPL", &args, 80),
            format!("{BULLET} REPL\n  code\n    1   log(1)")
        );
    }

    #[test]
    fn a_json_field_is_shown_as_numbered_code() {
        let args = Value::Object(vec![
            ("path".to_string(), text("/x")),
            ("body".to_string(), text("{\"key\":\"DM\"}")),
        ]);
        assert_eq!(
            call_fields(&plain(), "ConnectorPost", &args, 80),
            vec![
                "ConnectorPost",
                "path",
                "  /x",
                "body",
                "  1   {",
                "  2     \"key\": \"DM\"",
                "  3   }"
            ]
        );
    }

    #[test]
    fn call_fields_lists_each_argument_under_its_name() {
        let args = Value::Object(vec![
            ("command".to_string(), text("rm -rf /tmp/a")),
            ("description".to_string(), text("Remove a")),
            ("timeout".to_string(), Value::Number(5.0)),
        ]);
        assert_eq!(
            call_fields(&plain(), "Bash", &args, 80),
            vec![
                "Bash",
                "command",
                "  rm -rf /tmp/a",
                "description",
                "  Remove a",
                "timeout",
                "  5"
            ]
        );
    }

    #[test]
    fn call_fields_wraps_long_values_and_caps_rows() {
        let args = Value::Object(vec![("q".to_string(), text("aaaa bbbb cccc"))]);
        assert_eq!(
            call_fields(&plain(), "f", &args, 11),
            vec!["f", "q", "  aaaa bbbb", "  cccc"]
        );
        let many = (1..=20)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let args = Value::Object(vec![("q".to_string(), text(&many))]);
        let lines = call_fields(&plain(), "f", &args, 80);
        assert_eq!(lines.len(), 2 + FIELD_ROWS + 1);
        assert_eq!(lines.last().map(String::as_str), Some("  … +8 lines"));
    }

    #[test]
    fn call_label_cuts_long_arguments() {
        let args = Value::Object(vec![("q".to_string(), text("abcdefghijkl"))]);
        assert_eq!(call_label(&plain(), "f", &args, 8), "f(abcd…)");
    }

    #[test]
    fn result_preview_shows_three_lines_then_a_count() {
        let lines = result_preview(&plain(), "a\nb\nc\nd", false, 80);
        assert_eq!(
            lines,
            vec!["a", "b", "c", "… +1 line (click or ctrl+o to expand)"]
        );
    }

    #[test]
    fn full_result_keeps_every_line() {
        assert_eq!(
            result_full(&plain(), "a\nb\nc\nd\n", false),
            ["a", "b", "c", "d"]
        );
    }

    #[test]
    fn error_preview_is_marked_with_a_cross_not_only_red() {
        let lines = result_preview(&plain(), "boom\nmore", true, 80);
        assert_eq!(lines, vec!["✗ boom", "more"]);
    }

    #[test]
    fn a_long_error_still_fits_under_the_branch() {
        let lines = result_preview(&plain(), &"x".repeat(100), true, 40);
        assert_eq!(width(&lines[0]), 40 - BRANCH_INDENT);
    }

    #[test]
    fn diff_preview_counts_changes_and_skips_headers() {
        let diff = "Index: f\n===\n--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n";
        let lines = result_preview(&plain(), diff, false, 80);
        assert_eq!(
            lines,
            vec!["Updated with 1 addition and 1 removal", "-old", "+new"]
        );
    }

    #[test]
    fn branch_hangs_under_the_first_line() {
        let lines = vec!["a".to_string(), "b".to_string()];
        assert_eq!(branch(&lines), "    a\n    b");
    }
}
