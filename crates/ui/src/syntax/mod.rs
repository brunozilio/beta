mod dialect;
mod languages;
mod scan;

use std::ops::Range;

pub use languages::language;
pub use scan::spans;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Keyword,
    String,
    Number,
    Comment,
    Function,
    Type,
    Constant,
}

pub type Span = (Range<usize>, Kind);

pub struct Lang {
    keywords: &'static [&'static str],
    types: &'static [&'static str],
    line_comments: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    quotes: &'static [&'static str],
    multiline: &'static [&'static str],
    dialect: Dialect,
    any_case: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialect {
    Plain,
    Rust,
    Markup,
    Keys,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    close: Option<&'static str>,
    comment: bool,
    raw: bool,
}

#[cfg(test)]
mod tests {
    use super::{Kind, State, language, spans};

    fn kinds(path: &str, lines: &[&str]) -> Vec<Vec<(String, Kind)>> {
        let lang = language(path).unwrap();
        let mut state = State::default();
        lines
            .iter()
            .map(|line| {
                spans(lang, line, &mut state)
                    .into_iter()
                    .map(|(range, kind)| (line[range].to_string(), kind))
                    .collect()
            })
            .collect()
    }

    fn pairs(items: &[(&str, Kind)]) -> Vec<(String, Kind)> {
        items
            .iter()
            .map(|(text, kind)| (text.to_string(), *kind))
            .collect()
    }

    #[test]
    fn rust_tokens_get_their_kinds() {
        let lines = kinds("a/b.rs", &["let x: u8 = parse(\"a\\\"b\", 42); // done"]);
        assert_eq!(
            lines[0],
            pairs(&[
                ("let", Kind::Keyword),
                ("u8", Kind::Type),
                ("parse", Kind::Function),
                ("\"a\\\"b\"", Kind::String),
                ("42", Kind::Number),
                ("// done", Kind::Comment),
            ])
        );
    }

    #[test]
    fn rust_tells_lifetimes_from_chars_and_macros_from_calls() {
        let lines = kinds("x.rs", &["fn f<'a>(c: char) -> Vec<&'a str> { vec!['x'] }"]);
        assert_eq!(
            lines[0],
            pairs(&[
                ("fn", Kind::Keyword),
                ("'a", Kind::Type),
                ("char", Kind::Type),
                ("Vec", Kind::Type),
                ("'a", Kind::Type),
                ("str", Kind::Type),
                ("vec", Kind::Constant),
                ("'x'", Kind::String),
            ])
        );
    }

    #[test]
    fn block_comments_and_template_strings_carry_across_lines() {
        let lines = kinds("a.ts", &["/* one", "two */ const a = `x", "y` + 1"]);
        assert_eq!(lines[0], pairs(&[("/* one", Kind::Comment)]));
        assert_eq!(
            lines[1],
            pairs(&[
                ("two */", Kind::Comment),
                ("const", Kind::Keyword),
                ("`x", Kind::String),
            ])
        );
        assert_eq!(
            lines[2],
            pairs(&[("y`", Kind::String), ("1", Kind::Number)])
        );
    }

    #[test]
    fn rust_raw_strings_and_attributes_are_whole_tokens() {
        let lines = kinds(
            "x.rs",
            &[
                "#[derive(Debug)] let s = r#\"a \"quoted\" b\"#;",
                "let t = r\"one",
                "two\";",
            ],
        );
        assert_eq!(
            lines[0],
            pairs(&[
                ("#[derive(Debug)]", Kind::Constant),
                ("let", Kind::Keyword),
                ("r#\"a \"quoted\" b\"#", Kind::String),
            ])
        );
        assert_eq!(lines[1][1], ("r\"one".to_string(), Kind::String));
        assert_eq!(lines[2][0], ("two\"".to_string(), Kind::String));
    }

    #[test]
    fn markup_tags_and_attributes_are_coloured_but_text_is_not() {
        let lines = kinds("a.html", &["<div class=\"x\">Hello World</div>"]);
        assert_eq!(
            lines[0],
            pairs(&[
                ("div", Kind::Keyword),
                ("class", Kind::Function),
                ("\"x\"", Kind::String),
                ("div", Kind::Keyword),
            ])
        );
    }

    #[test]
    fn config_keys_and_decorators_stand_out() {
        let json = kinds("a.json", &["{\"name\": \"x\", \"on\": true}"]);
        assert_eq!(
            json[0],
            pairs(&[
                ("\"name\"", Kind::Function),
                ("\"x\"", Kind::String),
                ("\"on\"", Kind::Function),
                ("true", Kind::Keyword),
            ])
        );
        let toml = kinds("a.toml", &["name = \"x\""]);
        assert_eq!(toml[0][0], ("name".to_string(), Kind::Function));
        let python = kinds("a.py", &["@app.route"]);
        assert_eq!(python[0][0], ("@app.route".to_string(), Kind::Constant));
    }

    #[test]
    fn sql_keywords_match_in_any_case_and_unknown_files_have_no_language() {
        let lines = kinds("q.sql", &["SELECT id FROM t -- all"]);
        assert_eq!(lines[0][0], ("SELECT".to_string(), Kind::Keyword));
        assert_eq!(lines[0][2], ("-- all".to_string(), Kind::Comment));
        assert!(language("notes.txt").is_none());
    }
}
