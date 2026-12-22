use super::*;

fn numbered(count: usize, width: usize) -> String {
    (1..=count)
        .map(|at| format!("line {at:0>width$}\n"))
        .collect()
}

#[test]
fn short_output_is_returned_untouched() {
    let text = "one\ntwo\nthree\n";
    assert_eq!(cut(text, 100, "filter it"), text);
    assert_eq!(cut("", 0, "filter it"), "");
}

#[test]
fn the_first_and_last_lines_are_kept_with_a_note_on_what_was_left_out() {
    let text = numbered(1000, 6);
    let out = cut(&text, 5_000, "filter it with grep");
    assert!(out.starts_with("line 000001\nline 000002\n"));
    assert!(out.contains("line 000040\n... "));
    assert!(!out.contains("line 000041\n"));
    assert!(out.contains("880 lines (10560 characters) left out here\nline 000921\n"));
    assert!(out.contains("line 001000\n... only the first and last lines were kept"));
    assert!(out.ends_with("filter it with grep"));
}

#[test]
fn lines_that_look_like_errors_in_the_middle_are_kept_up_to_a_count() {
    let mut text = numbered(300, 4);
    text.push_str("[ERROR] Tests run: 3, Failures: 1\n");
    text.push_str("Caused by: java.lang.IllegalStateException: boom\n");
    text.push_str(&"thread 'main' panicked at src/lib.rs\n".repeat(30));
    text.push_str(&numbered(300, 4));
    let out = cut(&text, 5_000, "read the log");
    assert!(out.contains("... 20 of them look like errors:\n[ERROR] Tests run: 3"));
    assert!(out.contains("Caused by: java.lang.IllegalStateException: boom\n"));
    assert_eq!(out.matches("panicked").count(), 18);
    assert!(out.contains("panicked at src/lib.rs\n... the last lines:\nline 0221\n"));
}

#[test]
fn one_long_line_is_cut_on_a_character_boundary_within_the_limit() {
    let text = format!("{}{}", "é".repeat(10_000), "ü".repeat(10_000));
    let out = cut(&text, 4_000, "ask for less");
    assert!(out.starts_with(&"é".repeat(1_000)));
    assert!(!out.starts_with(&"é".repeat(1_001)));
    assert!(out.contains(&format!("{}\n... only", "ü".repeat(2_000))));
    assert!(!out.contains(&"ü".repeat(2_001)));
    assert!(out.contains("1 lines (17000 characters) left out here"));
    assert!(out.chars().count() < 4_000);
}

#[test]
fn the_cut_output_stays_within_the_limit_however_long_the_lines() {
    let text = format!("{}\n", "x".repeat(900)).repeat(500);
    let out = cut(&text, 30_000, "filter it");
    assert!(out.chars().count() <= 30_000);
    assert!(out.contains("left out here"));
}
