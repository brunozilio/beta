use super::*;
use crate::theme::Level;

fn plain() -> Theme {
    Theme::new(Level::Plain)
}

#[test]
fn echo_marks_the_first_row_and_indents_the_rest() {
    assert_eq!(echo(&plain(), "a\nb", 10), "❯ a\n  b");
}

#[test]
fn a_shell_line_echoes_with_the_shell_mark_in_the_shell_colour() {
    assert_eq!(echo(&plain(), "!ls -la", 20), "! ls -la");
    let coloured = echo(&Theme::new(Level::TrueColor), "!ls", 20);
    assert!(coloured.contains("\x1b[38;2;253;93;177mls"), "{coloured:?}");
    assert!(!coloured.contains(POINTER));
}

#[test]
fn a_shell_line_sits_on_a_pink_band_and_a_message_on_the_grey_one() {
    let dark = Theme::new(Level::TrueColor).with_shade(crate::theme::Shade::Dark);
    let shell = echo(&dark, "!ls", 20);
    assert!(shell.contains("48;2;72;30;54"), "{shell:?}");
    assert!(!shell.contains("48;2;55;55;55"), "{shell:?}");
    let message = echo(&dark, "ls", 20);
    assert!(message.contains("48;2;55;55;55"), "{message:?}");
}

#[test]
fn box_pads_every_row_to_the_widest_line() {
    assert_eq!(
        box_text(&plain(), &["ab", "c"]),
        "╭────╮\n│ ab │\n│ c  │\n╰────╯"
    );
}

#[test]
fn todo_lines_mark_each_status() {
    assert_eq!(todo_lines(&plain(), &[]), vec!["(no tasks)"]);
    let todos = [
        TodoLine {
            content: "a".to_string(),
            status: TodoStatus::Pending,
        },
        TodoLine {
            content: "b".to_string(),
            status: TodoStatus::InProgress,
        },
        TodoLine {
            content: "c".to_string(),
            status: TodoStatus::Completed,
        },
    ];
    assert_eq!(todo_lines(&plain(), &todos), vec!["☐ a", "◐ b", "☒ c"]);
}

#[test]
fn frame_draws_a_box_of_the_given_width() {
    let lines = frame(&plain(), &["hi".to_string()], 10, Tone::Dim);
    assert_eq!(lines, vec!["╭────────╮", "│ hi     │", "╰────────╯"]);
}

#[test]
fn echo_shows_each_known_mention_as_a_chip_in_place() {
    let known = Known {
        agents: vec![crate::editor::MenuEntry {
            name: "explore".to_string(),
            description: String::new(),
        }],
        ..Known::default()
    };
    assert_eq!(
        echo_with(&plain(), "use @explore now", &known, 40),
        "❯ use  agent  explore  now"
    );
    assert_eq!(
        echo_with(&plain(), "hi @nobody", &known, 40),
        "❯ hi @nobody"
    );
}
