use super::editor_rows;
use crate::editor::Line;
use crate::mention::Known;
use crate::terminal::INPUT_ROWS;

#[test]
fn editor_rows_report_where_the_cursor_is() {
    let line = Line {
        text: "abc".to_string(),
        cursor: 1,
    };
    assert_eq!(
        editor_rows(&line, &Known::default(), 20),
        (vec!["abc".to_string()], Some((0, 1)))
    );
    let second = Line::of("ab\ncd");
    assert_eq!(editor_rows(&second, &Known::default(), 20).1, Some((1, 2)));
}

#[test]
fn input_box_keeps_only_the_last_rows() {
    let text = "x\n".repeat(20);
    let line = Line::of(&text);
    let (rows, at) = editor_rows(&line, &Known::default(), 20);
    assert_eq!(rows.len(), INPUT_ROWS);
    assert_eq!(at, Some((INPUT_ROWS - 1, 0)));
}

#[test]
fn a_mention_shows_as_a_chip_and_the_cursor_counts_its_width() {
    let known = Known {
        agents: vec![crate::editor::MenuEntry {
            name: "explore".to_string(),
            description: String::new(),
        }],
        ..Known::default()
    };
    let (rows, at) = editor_rows(&Line::of("@explore hi"), &known, 40);
    let raw = "\u{a0}agent\u{a0}\u{a0}explore\u{a0} hi".to_string();
    assert_eq!(rows, vec![raw]);
    assert_eq!(at, Some((0, 19)));
    let (beside, at) = editor_rows(&Line::of("@explore"), &known, 40);
    assert_eq!(
        beside,
        vec!["\u{a0}agent\u{a0}\u{a0}explore\u{a0}".to_string()]
    );
    assert_eq!(at, Some((0, 16)));
    let inside = Line {
        text: "@explore".to_string(),
        cursor: 4,
    };
    assert_eq!(
        editor_rows(&inside, &known, 40),
        (vec!["@explore".to_string()], Some((0, 4)))
    );
}

#[test]
fn rows_of_chips_get_a_blank_row_between_them_and_the_cursor_follows() {
    let known = Known {
        agents: vec![crate::editor::MenuEntry {
            name: "explore".to_string(),
            description: String::new(),
        }],
        ..Known::default()
    };
    let (rows, at) = editor_rows(&Line::of("@explore @explore hi"), &known, 20);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1], "");
    assert_eq!(at, Some((2, 19)));
}
