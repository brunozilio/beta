use super::rows::hunk_rows;
use super::{Ctx, Hunk, TAB};
use crate::syntax;
use crate::theme::{BULLET, Theme, line_count};
use json::Value;

const SCRIPT: &str = "script.js";
const CODE_ROWS: usize = 20;
const CODE_INDENT: &str = "  ";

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

pub fn script_call(
    theme: &Theme,
    name: &str,
    args: &Value,
    script: &str,
    columns: usize,
) -> String {
    let mut head = format!("{} {}", theme.green(BULLET), theme.bold(name));
    if let Some(about) = args.get("description").and_then(Value::as_str) {
        head.push_str(&format!(" {}", theme.dim(about)));
    }
    let room = columns.saturating_sub(CODE_INDENT.len());
    let rows = code(theme, SCRIPT, script, room);
    let hidden = rows.len().saturating_sub(CODE_ROWS);
    let mut out = vec![head];
    out.extend(
        rows.iter()
            .take(CODE_ROWS)
            .map(|row| format!("{CODE_INDENT}{row}")),
    );
    if hidden > 0 {
        let more = format!("{CODE_INDENT}… +{}", line_count(hidden));
        out.push(theme.dim(&more));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Level, strip};

    fn plain() -> Theme {
        Theme::new(Level::Plain)
    }

    #[test]
    fn code_rows_are_numbered_without_diff_signs() {
        let rows = code(&plain(), "a.js", "var a = 1;\n\tlog(a)\n", 80);
        assert_eq!(rows, ["1   var a = 1;", "2       log(a)"]);
    }

    #[test]
    fn code_is_coloured_by_its_language() {
        let rows = code(&Theme::new(Level::TrueColor), "a.js", "var a = 'x';", 80);
        assert!(rows[0].contains('\x1b'));
        assert_eq!(strip(&rows[0]), "1   var a = 'x';");
    }

    #[test]
    fn a_script_call_shows_its_name_description_and_numbered_code() {
        let args = Value::Object(vec![(
            "description".to_string(),
            Value::String("Make it".to_string()),
        )]);
        let shown = script_call(&plain(), "REPL", &args, "a\nb", 80);
        assert_eq!(shown, format!("{BULLET} REPL Make it\n  1   a\n  2   b"));
    }

    #[test]
    fn a_long_script_is_cut_with_a_count() {
        let script = (1..=25)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let shown = script_call(&plain(), "REPL", &Value::Null, &script, 80);
        let rows: Vec<&str> = shown.split('\n').collect();
        assert_eq!(rows.len(), 1 + CODE_ROWS + 1);
        assert_eq!(rows.last().copied(), Some("  … +5 lines"));
    }
}
