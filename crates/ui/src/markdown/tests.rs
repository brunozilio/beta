use super::*;
use crate::theme::Level;

fn plain() -> Theme {
    Theme::new(Level::Plain)
}

fn render(lines: &[&str]) -> Vec<Option<String>> {
    let theme = plain();
    let mut markdown = Markdown::new();
    lines
        .iter()
        .map(|line| markdown.line(&theme, line))
        .collect()
}

#[test]
fn headings_render_their_text_in_bold() {
    let theme = Theme::new(Level::TrueColor);
    assert_eq!(render(&["# Title"]), vec![Some("Title".to_string())]);
    assert!(theme.bold("x").starts_with("\x1b[1m"));
    assert_eq!(render(&["#nospace"]), vec![Some("#nospace".to_string())]);
    assert_eq!(
        render(&["####### seven"]),
        vec![Some("####### seven".to_string())]
    );
}

#[test]
fn bullets_become_dots_and_keep_indent() {
    assert_eq!(render(&["  - item"]), vec![Some("  • item".to_string())]);
    assert_eq!(render(&["* item"]), vec![Some("• item".to_string())]);
    assert_eq!(render(&["-item"]), vec![Some("-item".to_string())]);
}

#[test]
fn quotes_get_a_bar() {
    assert_eq!(render(&["> hi"]), vec![Some("▎ hi".to_string())]);
    assert_eq!(render(&[">hi"]), vec![Some("▎ hi".to_string())]);
}

#[test]
fn fences_toggle_and_their_lines_are_not_prose() {
    let lines = render(&["```rust", "let **x** = 1;", "```", "**done**"]);
    assert_eq!(
        lines,
        vec![
            None,
            Some("let **x** = 1;".to_string()),
            None,
            Some("done".to_string())
        ]
    );
}

#[test]
fn inline_styles_strip_their_markers_in_plain_text() {
    let theme = plain();
    assert_eq!(inline(&theme, "a **b** `c` *d* e"), "a b c d e");
    assert_eq!(inline(&theme, "(*x*)"), "(x)");
}

#[test]
fn inline_keeps_unbalanced_and_spaced_stars() {
    let theme = plain();
    assert_eq!(inline(&theme, "2 * 3 * 4"), "2 * 3 * 4");
    assert_eq!(inline(&theme, "**open"), "**open");
    assert_eq!(inline(&theme, "a*b*c"), "a*b*c");
}

#[test]
fn inline_styles_use_escape_codes_when_coloured() {
    let theme = Theme::new(Level::Ansi16);
    assert_eq!(inline(&theme, "`c`"), "\x1b[94mc\x1b[39m");
    assert_eq!(inline(&theme, "**b**"), "\x1b[1mb\x1b[22m");
    assert_eq!(inline(&theme, "*i*"), "\x1b[3mi\x1b[23m");
}

#[test]
fn inline_handles_multibyte_text() {
    assert_eq!(inline(&plain(), "é **ü** ☃"), "é ü ☃");
}
