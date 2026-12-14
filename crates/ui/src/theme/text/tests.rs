use super::*;

#[test]
fn strip_and_width_ignore_escape_codes() {
    let styled = "\x1b[1mhi\x1b[22m";
    assert_eq!(strip(styled), "hi");
    assert_eq!(width(styled), 2);
    assert_eq!(width("é⏺"), 2);
}

#[test]
fn clip_marks_the_cut_with_an_ellipsis() {
    assert_eq!(clip("abcdefgh", 5), "abcd…");
    assert_eq!(clip("abc", 5), "abc");
    assert_eq!(clip("abc", 0), "…");
}

#[test]
fn clip_closes_a_link_it_cuts() {
    let clipped = clip(
        "\x1b]8;;https://a.test\x1b\\https://a.test\x1b]8;;\x1b\\",
        5,
    );
    assert!(clipped.ends_with(&format!("…{RESET}{LINK_OFF}")));
    assert_eq!(strip(&clipped), "http…");
}

#[test]
fn clip_keeps_escape_codes_and_resets_them() {
    assert_eq!(clip("\x1b[2mabcdef\x1b[22m", 3), "\x1b[2mab…\x1b[0m");
}

#[test]
fn fit_strips_styles_only_when_cutting() {
    assert_eq!(fit("\x1b[2mab\x1b[22m", 5), "\x1b[2mab\x1b[22m");
    assert_eq!(fit("\x1b[2mabcdef\x1b[22m", 3), "ab…");
}

#[test]
fn highlight_inverts_the_chosen_columns_in_one_plain_style() {
    assert_eq!(highlight("abcdef", 1, 3), "a\x1b[0m\x1b[7mbc\x1b[0mdef");
    assert_eq!(highlight("abc", 1, usize::MAX), "a\x1b[0m\x1b[7mbc\x1b[0m");
    assert_eq!(highlight("abc", 5, 9), "abc");
    assert_eq!(highlight("abc", 2, 2), "abc");
    assert_eq!(
        highlight("\x1b[36mab\x1b[39mc", 1, 2),
        "\x1b[36ma\x1b[0m\x1b[7mb\x1b[0m\x1b[36m\x1b[39mc"
    );
}

#[test]
fn spread_puts_the_right_text_at_the_edge_when_it_fits() {
    assert_eq!(spread("ab", "cd", 10), "ab      cd");
    assert_eq!(spread("ab", "cd", 4), "ab");
}

#[test]
fn window_keeps_the_selection_inside_the_visible_rows() {
    assert_eq!(window_around(10, 9, 8), 2..10);
    assert_eq!(window_around(3, 0, 8), 0..3);
    assert_eq!(window_around(10, 0, 8), 0..8);
}

#[test]
fn width_counts_cells_so_wide_characters_take_two_and_marks_none() {
    assert_eq!(width("漢字"), 4);
    assert_eq!(width("Ａ"), 2);
    assert_eq!(width("😀"), 2);
    assert_eq!(width("e\u{0301}"), 1);
    assert_eq!(width("\x1b[1m漢\x1b[22m"), 2);
}

#[test]
fn clip_and_pad_count_cells_and_never_cut_a_wide_character_in_half() {
    assert_eq!(clip("漢漢漢", 4), "漢…");
    assert_eq!(clip("漢漢", 4), "漢漢");
    assert_eq!(clip("a漢漢", 4), "a漢…");
    assert_eq!(pad("漢", 4), "漢  ");
    assert_eq!(spread("漢", "字", 6), "漢  字");
}

#[test]
fn highlight_selects_a_wide_character_whole_from_either_of_its_columns() {
    assert_eq!(highlight("a漢b", 2, 3), "a\x1b[0m\x1b[7m漢\x1b[0mb");
    assert_eq!(highlight("a漢b", 3, 4), "a漢\x1b[0m\x1b[7mb\x1b[0m");
}
