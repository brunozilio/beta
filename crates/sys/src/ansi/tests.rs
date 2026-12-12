use super::strip;

#[test]
fn removes_colour_cursor_and_title_sequences() {
    assert_eq!(strip("\u{1b}[31mred\u{1b}[0m"), "red");
    assert_eq!(strip("a\u{1b}[2K\u{1b}[1;5Hb"), "ab");
    assert_eq!(strip("\u{1b}]0;title\u{7}text"), "text");
    assert_eq!(strip("\u{1b}]8;;http://x\u{1b}\\link"), "link");
    assert_eq!(strip("\u{1b}(Bplain"), "plain");
}

#[test]
fn keeps_plain_and_unicode_text() {
    assert_eq!(strip("héllo → ok\n"), "héllo → ok\n");
    assert_eq!(strip("a\u{1b}"), "a");
}

#[test]
fn a_line_shows_what_its_last_carriage_return_left_and_loses_its_colours() {
    assert_eq!(
        super::as_shown("  0 %\r 50 %\r100 %\n\u{1b}[31mdone\u{1b}[0m\r\n"),
        "100 %\ndone\n"
    );
}
