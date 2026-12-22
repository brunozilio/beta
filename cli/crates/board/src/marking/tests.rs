use super::Marks;
use crate::card::Card;
use crate::testing::{Scratch, parsed};

const ALONE: &str = r#"[{"name":"","path":"/w","pull":null}]"#;

#[test]
fn a_task_is_marked_only_while_its_work_may_be_published_without_asking() {
    let folder = Scratch::new("marks");
    let mark = folder.0.join("reviewed/task-1");
    let place = folder.0.join("tasks/task-1");
    let mut marks = Marks::new(&folder.0);
    let mut card = Card::blank("a", Vec::new());
    card.say("worktree", &place.to_string_lossy());
    let mut look = |fields: &[(&'static str, &str)]| {
        for (name, value) in fields {
            card.set(name, parsed(value));
        }
        marks.keep(&card);
        mark.exists()
    };
    assert!(look(&[("trees", "[]")]));
    assert!(!look(&[("trees", ALONE), ("column", r#""working""#)]));
    assert!(!look(&[
        ("column", r#""review""#),
        ("gate", r#"{"print":"p"}"#)
    ]));
    assert!(look(&[("gate", r#"{"print":"p","done":"p"}"#)]));
    assert!(look(&[("state", r#""running""#)]));
    assert!(!look(&[("gate", r#"{"print":"new","done":"p"}"#)]));
    assert!(look(&[("pull", r#"{"state":"OPEN"}"#)]));
    assert!(!look(&[("pull", "null")]));
    assert!(look(&[("column", r#""done""#)]));
    marks.drop(&card);
    assert!(!mark.exists());
}

#[test]
fn a_mark_left_behind_goes_when_the_board_opens_and_no_other_folder_is_marked() {
    let folder = Scratch::new("marks-left");
    folder.write("reviewed/task-1", "");
    let mut card = Card::blank("a", Vec::new());
    card.set("trees", parsed(ALONE));
    card.say("worktree", &folder.0.join("tasks/task-1").to_string_lossy());
    Marks::new(&folder.0).keep(&card);
    assert!(!folder.0.join("reviewed/task-1").exists());
    card.set("trees", parsed("[]"));
    card.say("worktree", "/elsewhere/task-2");
    Marks::new(&folder.0).keep(&card);
    assert!(!folder.0.join("reviewed/task-2").exists());
}
