use super::moved;
use crate::editor::{Line, MenuEntry};
use crate::mention::Known;

fn at(text: &str, cursor: usize) -> Line {
    Line {
        text: text.to_string(),
        cursor,
    }
}

#[test]
fn up_and_down_move_between_the_rows_of_a_typed_newline_keeping_the_column() {
    let text = "first line\nsecond";
    let known = Known::default();
    assert_eq!(moved(&at(text, 14), &known, 40, true), Some(3));
    assert_eq!(moved(&at(text, 3), &known, 40, false), Some(14));
    assert_eq!(moved(&at(text, 9), &known, 40, false), Some(17));
    assert_eq!(moved(&at(text, 3), &known, 40, true), None);
    assert_eq!(moved(&at(text, 14), &known, 40, false), None);
}

#[test]
fn up_moves_between_the_rows_a_long_line_wraps_into() {
    let text = "one two three four";
    let known = Known::default();
    assert_eq!(moved(&at(text, 18), &known, 12, true), Some(7));
}

#[test]
fn a_chip_is_never_entered_and_the_blank_row_between_chip_rows_is_skipped() {
    let known = Known {
        agents: vec![MenuEntry {
            name: "explore".to_string(),
            description: String::new(),
        }],
        ..Known::default()
    };
    let text = "@explore @explore hi";
    let up = moved(&at(text, 20), &known, 20, true);
    assert!(matches!(up, Some(0) | Some(8)));
}

#[test]
fn up_and_down_cross_a_hundred_kilobyte_entry_from_a_single_layout() {
    let text = "word ".repeat(20_000);
    let known = Known::default();
    let started = std::time::Instant::now();
    let up = moved(&at(&text, text.len()), &known, 80, true).expect("a row above");
    let down = moved(&at(&text, up), &known, 80, false).expect("a row below");
    assert!(up < down && down <= text.len());
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn up_keeps_the_screen_column_across_rows_of_wide_characters() {
    let text = "漢字漢字\nabcdefgh";
    let known = Known::default();
    assert_eq!(moved(&at(text, 17), &known, 40, true), Some(6));
}
