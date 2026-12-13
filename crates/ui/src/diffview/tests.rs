use super::{call_label, render, target};
use crate::theme::{Level, Shade, Theme, strip};

const DIFF: &str = "--- a.rs\n+++ a.rs\n@@ -9,3 +9,3 @@\n a\n-let x = old(1);\n+let x = new(1);\n d\n@@ -40,1 +40,2 @@\n e\n+g\n";

#[test]
fn rows_carry_numbers_signs_and_hunk_breaks() {
    let view = render(&Theme::new(Level::Plain), DIFF, 80);
    assert_eq!(
        view.rows,
        vec![
            " 9   a",
            "10 - let x = old(1);",
            "10 + let x = new(1);",
            "11   d",
            " ⋮",
            "40   e",
            "41 + g",
        ]
    );
    assert_eq!((view.added, view.removed, view.created), (2, 1, false));
    assert_eq!(view.path, "a.rs");
}

#[test]
fn the_call_is_named_by_what_it_does_to_the_file() {
    let plain = Theme::new(Level::Plain);
    assert_eq!(target(DIFF), Some(("a.rs", false)));
    assert_eq!(call_label(&plain, DIFF).unwrap(), "Update(a.rs) +2 -1");
    let created = "--- n.rs\n+++ n.rs\n@@ -0,0 +1,1 @@\n+x\n";
    assert_eq!(call_label(&plain, created).unwrap(), "Write(n.rs)");
    assert_eq!(call_label(&plain, "nothing"), None);
}

#[test]
fn long_lines_wrap_under_the_code_and_keep_their_background() {
    let theme = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
    let diff = "--- f\n+++ f\n@@ -0,0 +1,1 @@\n+abcdefghij\n";
    let view = render(&theme, diff, 9);
    let plain: Vec<String> = view.rows.iter().map(|row| strip(row)).collect();
    assert_eq!(plain, vec!["1 + abcde", "    fghij"]);
    assert!(view.rows[1].starts_with("\x1b[0;38;2;110;205;125;48;2;22;58;28m    "));
    assert!(view.created);
}

#[test]
fn long_lines_break_between_words_when_a_space_fits() {
    let theme = Theme::new(Level::Plain);
    let diff = "--- f\n+++ f\n@@ -0,0 +1,1 @@\n+not yet cloned into the workspace\n";
    let view = render(&theme, diff, 20);
    let plain: Vec<String> = view
        .rows
        .iter()
        .map(|row| strip(row).trim_end().to_string())
        .collect();
    assert_eq!(
        plain,
        vec!["1 + not yet cloned", "    into the", "    workspace"]
    );
}

#[test]
fn changed_lines_get_syntax_colours_over_their_background() {
    let theme = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
    let view = render(&theme, DIFF, 80);
    assert!(view.rows[2].contains("\x1b[0;38;2;198;120;221;48;2;22;58;28mlet"));
    assert!(view.rows[2].contains("\x1b[0;38;2;97;175;239;48;2;38;108;50mnew"));
}

#[test]
fn full_shows_every_row() {
    let diff = format!("--- f\n+++ f\n@@ -0,0 +1,30 @@\n{}", "+x\n".repeat(30));
    let theme = Theme::new(Level::Plain);
    let view = render(&theme, &diff, 80);
    let full = view.full(&theme);
    assert_eq!(full.len(), 31);
    assert_eq!(full[0], "Wrote 30 lines to f");
}

#[test]
fn an_update_result_starts_with_the_diff_rows() {
    let theme = Theme::new(Level::Plain);
    let full = render(&theme, DIFF, 80).full(&theme);
    assert_eq!(full[0], " 9   a");
    assert_eq!(full.len(), 7);
}
