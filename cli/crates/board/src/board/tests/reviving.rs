use super::{Bench, admin, bench, built, call, finishes, until, waited};
use crate::Board;
use crate::card::Card;
use crate::lanes::tests::{at, crowded, emptied};
use crate::tasks::{path_of, trees_of};
use crate::testing::Scratch;
use crate::value::text;
use json::Value;
use std::fs;

fn merged(folder: &Scratch, board: &Board) -> String {
    let id = built(folder, board);
    finishes(board, &id);
    folder.write("log.state", "MERGED");
    board.flow.delivery.refresh(&board.flow);
    let card = board.flow.card(&id).unwrap();
    assert!(card.is("column", "done") && !path_of(&trees_of(&card)[0]).exists());
    fs::remove_file(folder.0.join("log.created")).unwrap();
    fs::remove_file(folder.0.join("log.state")).unwrap();
    id
}

fn asked(board: &Board, id: &str) -> Card {
    let line = format!("POST /api/cards/{id}/message");
    let (status, _) = call(board, &admin(), (&line, r#"{"text":"dawdle"}"#));
    assert_eq!(status, 200);
    until(board, id, |card| {
        text(card, "column") == "working" && text(card, "state") == "running"
    });
    board.flow.card(id).unwrap()
}

#[test]
fn a_message_to_a_merged_task_gives_its_agent_the_code_back_on_a_new_branch() {
    let Bench { folder, board } = bench("revived");
    let id = merged(&folder, &board);
    let card = asked(&board, &id);
    let tree = trees_of(&card)[0].clone();
    assert!(path_of(&tree).join("a.ts").exists());
    assert_eq!(text(&tree, "branch"), "task/task-000000-ship-it-2");
    assert!(card.is("branch", "task/task-000000-ship-it-2"));
    assert_eq!(card.0.get("pull"), Some(&Value::Null));
    folder.write("log.go", "");
    waited(|| board.working() == 0);
    let card = board.flow.card(&id).unwrap();
    assert!(card.is("column", "done"));
    let said = Value::Array(card.items().to_vec()).to_json();
    assert!(!said.contains("still has conflicts"), "{said}");
    board.stop();
}

#[test]
fn a_question_to_a_merged_task_that_waits_for_a_place_leaves_it_done() {
    let Bench { folder, board } = bench("revived-full");
    let id = merged(&folder, &board);
    let holder = crowded(&board);
    let line = format!("POST /api/cards/{id}/message");
    let (status, _) = call(&board, &admin(), (&line, r#"{"text":"go on"}"#));
    assert_eq!(status, 200);
    let card = board.flow.card(&id).unwrap();
    assert!(card.is("column", "working") && at(1)(&card.0));
    assert!(!path_of(&trees_of(&card)[0]).exists());
    emptied(&board, &holder);
    waited(|| board.flow.card(&id).unwrap().is("column", "done"));
    waited(|| board.working() == 0);
    let card = board.flow.card(&id).unwrap();
    let tree = trees_of(&card)[0].clone();
    assert!(card.is("column", "done") && card.is("branch", "task/task-000000-ship-it"));
    assert_eq!(text(tree.get("pull").unwrap(), "state"), "MERGED");
    waited(|| !path_of(&tree).exists());
    assert!(folder.read("log").contains("go on"));
    board.stop();
}

#[test]
fn work_done_after_the_merge_goes_to_a_review_of_its_own() {
    let Bench { folder, board } = bench("regrown");
    let id = merged(&folder, &board);
    let card = asked(&board, &id);
    let path = path_of(&trees_of(&card)[0]);
    fs::write(path.join("more.ts"), "more\n").unwrap();
    folder.write("log.go", "");
    waited(|| board.flow.card(&id).unwrap().is("column", "review"));
    waited(|| board.working() == 0);
    let card = finishes(&board, &id);
    assert_eq!(text(card.get("pull").unwrap(), "state"), "OPEN");
    let log = folder.read("log");
    assert!(log.contains("--head task/task-000000-ship-it-2"), "{log}");
    board.stop();
}
