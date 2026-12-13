use super::*;
use crate::editor::edit;

fn press(undo: &mut Undo, line: &mut Line, key: Key) {
    let before = line.clone();
    edit(line, &key);
    if before.text != line.text {
        undo.changed(before, &key);
    } else {
        undo.pause();
    }
}

fn type_in(undo: &mut Undo, line: &mut Line, text: &str) {
    for c in text.chars() {
        press(undo, line, Key::Text(c.to_string()));
    }
}

#[test]
fn typing_is_undone_a_word_at_a_time() {
    let (mut undo, mut line) = (Undo::default(), Line::default());
    type_in(&mut undo, &mut line, "hello big world");
    line = undo.undo(&line).unwrap_or_default();
    assert_eq!(line.text, "hello big ");
    line = undo.undo(&line).unwrap_or_default();
    assert_eq!(line.text, "hello ");
    line = undo.undo(&line).unwrap_or_default();
    assert_eq!(line.text, "");
    assert_eq!(undo.undo(&line), None);
}

#[test]
fn redo_walks_forward_again_until_a_new_change() {
    let (mut undo, mut line) = (Undo::default(), Line::default());
    type_in(&mut undo, &mut line, "one two");
    line = undo.undo(&line).unwrap_or_default();
    line = undo.undo(&line).unwrap_or_default();
    line = undo.redo(&line).unwrap_or_default();
    assert_eq!(line.text, "one ");
    line = undo.redo(&line).unwrap_or_default();
    assert_eq!(line.text, "one two");
    assert_eq!(undo.redo(&line), None);
    line = undo.undo(&line).unwrap_or_default();
    type_in(&mut undo, &mut line, "x");
    assert_eq!(undo.redo(&line), None);
}

#[test]
fn erasing_in_a_row_is_one_step_and_moving_the_cursor_ends_it() {
    let (mut undo, mut line) = (Undo::default(), Line::default());
    type_in(&mut undo, &mut line, "abcd");
    press(&mut undo, &mut line, Key::Backspace);
    press(&mut undo, &mut line, Key::Backspace);
    press(&mut undo, &mut line, Key::Left);
    press(&mut undo, &mut line, Key::Backspace);
    line = undo.undo(&line).unwrap_or_default();
    assert_eq!(line.text, "ab");
    line = undo.undo(&line).unwrap_or_default();
    assert_eq!(line.text, "abcd");
}

#[test]
fn a_paste_or_a_kill_is_a_step_of_its_own() {
    let (mut undo, mut line) = (Undo::default(), Line::default());
    type_in(&mut undo, &mut line, "say");
    press(&mut undo, &mut line, Key::Text(" pasted text".into()));
    press(&mut undo, &mut line, Key::KillBefore);
    line = undo.undo(&line).unwrap_or_default();
    assert_eq!(line.text, "say pasted text");
    line = undo.undo(&line).unwrap_or_default();
    assert_eq!(line.text, "say");
}

#[test]
fn only_the_latest_hundred_steps_are_kept() {
    let (mut undo, mut line) = (Undo::default(), Line::default());
    for _ in 0..DEPTH + 5 {
        press(&mut undo, &mut line, Key::Text("ab".into()));
    }
    let mut steps = 0;
    while let Some(back) = undo.undo(&line) {
        line = back;
        steps += 1;
    }
    assert_eq!(steps, DEPTH);
    assert_eq!(line.text.len(), 10);
}
