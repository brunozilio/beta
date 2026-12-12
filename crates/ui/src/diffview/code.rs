use super::rows::hunk_rows;
use super::{Ctx, Hunk, TAB};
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
            Some(code(theme, DATA, &value.to_indented(JSON_STEP), columns))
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
        let rows = script(&Theme::new(Level::TrueColor), "var a = 'x';", 80);
        assert!(rows[0].contains('\x1b'));
        assert_eq!(strip(&rows[0]), "1   var a = 'x';");
    }

    #[test]
    fn json_text_is_laid_out_one_field_per_numbered_line() {
        let rows = json(&plain(), " {\"key\":\"DM\",\"id\":7} ", 80).unwrap_or_default();
        assert_eq!(
            rows,
            [
                "1   {",
                "2     \"key\": \"DM\",",
                "3     \"id\": 7",
                "4   }"
            ]
        );
    }

    #[test]
    fn text_that_is_not_a_json_object_or_list_is_left_alone() {
        for text in ["github.com\n  ok", "42", "\"x\"", "{broken", "[1,"] {
            assert_eq!(json(&plain(), text, 80), None, "{text}");
        }
    }

    #[test]
    fn tagged_output_is_laid_out_as_numbered_markup() {
        let text = "<repl-output>\n<result>\nok\n</result>\n</repl-output>\n";
        let rows = laid_out(&plain(), text, 80).unwrap_or_default();
        assert_eq!(
            rows,
            [
                "1   <repl-output>",
                "2   <result>",
                "3   ok",
                "4   </result>",
                "5   </repl-output>"
            ]
        );
        let coloured = markup(&Theme::new(Level::TrueColor), text, 80).unwrap_or_default();
        assert!(coloured[0].contains('\x1b'));
    }

    #[test]
    fn text_that_only_starts_with_a_tag_or_compares_numbers_is_left_alone() {
        for text in ["<b>bold</b> and more", "a < b", "<1>x</1>", "<br>", "plain"] {
            assert_eq!(markup(&plain(), text, 80), None, "{text}");
        }
    }
}
