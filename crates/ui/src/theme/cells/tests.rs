use super::*;

#[test]
fn wide_and_fullwidth_characters_and_emoji_take_two_cells() {
    for c in ['漢', 'あ', '한', 'Ａ', '｜', '😀', '🚀', '✅'] {
        assert_eq!(cell_width(c), 2, "{c}");
    }
}

#[test]
fn combining_marks_joiners_and_variation_selectors_take_no_cell() {
    for c in ['\u{0301}', '\u{036F}', '\u{200D}', '\u{FE00}', '\u{20D7}'] {
        assert_eq!(cell_width(c), 0, "{c:?}");
    }
}

#[test]
fn the_emoji_selector_counts_a_cell_so_a_widened_glyph_never_overflows() {
    assert_eq!(cell_width('\u{FE0F}'), 1);
    assert_eq!(cells("\u{2764}\u{FE0F}"), 2);
}

#[test]
fn everything_else_takes_one_cell() {
    for c in ['a', 'é', '│', '⏺', '●', '❯', '✻', '…', '☒', '␛'] {
        assert_eq!(cell_width(c), 1, "{c}");
    }
    assert_eq!(cells("ab漢e\u{0301}"), 5);
}

#[test]
fn the_tables_are_sorted_so_the_search_finds_every_range() {
    for table in [&ZERO[..], &WIDE[..]] {
        assert!(table.windows(2).all(|pair| pair[0].1 < pair[1].0));
        assert!(table.iter().all(|(first, last)| first <= last));
    }
}

#[test]
fn at_least_one_character_fits_even_when_it_is_wider_than_the_room() {
    assert_eq!(fitting("漢字".chars(), 1), 1);
    assert_eq!(fitting("漢字a".chars(), 4), 2);
    assert_eq!(fitting("ab漢".chars(), 3), 2);
    assert_eq!(fitting("".chars(), 3), 0);
}
