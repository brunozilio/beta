use super::{
    Bench, admin, asking, bench, call, call_of_nobody, operator, started_as, until, waited,
};
use crate::Board;
use crate::testing::Scratch;
use crate::value::{list, text};
use json::Value;

fn items(card: &Value) -> Vec<Value> {
    let named = |item: &&Value| text(item, "name") == "Prototype";
    list(card, "items").iter().filter(named).cloned().collect()
}

#[test]
fn a_prototype_becomes_a_drawing_with_its_own_pictures_and_keeps_its_patch() {
    let Bench { folder, board } = bench("prototyped");
    let id = asking(&board, "prototype it");
    let card = board.flow.card(&id).unwrap().0;
    let both = items(&card);
    let input = both[0].get("input").unwrap();
    assert_eq!(input.to_json(), r#"{"action":"show"}"#);
    let input = both[1].get("input").unwrap();
    assert_eq!(input.get("picks").unwrap().to_json(), "[null]");
    let route = format!(
        "GET /api/cards/{id}/drawing?name={}",
        text(input, "drawing")
    );
    let (status, found) = call(&board, &admin(), (&route, ""));
    assert_eq!((status, list(&found, "shots").len()), (200, 2));
    assert_eq!(list(&both[1], "images"), list(&found, "shots"));
    let shelf = folder.0.join("home/board/images").join(&id);
    let patch = std::fs::read_to_string(shelf.join(text(&found, "patch"))).unwrap();
    assert!(patch.starts_with("diff --git"));
    let shot = std::fs::read(shelf.join(list(&found, "shots")[1].as_str().unwrap())).unwrap();
    assert_eq!(shot, b"\x89PNG\r\n\x1a\n1");
    let task = std::path::PathBuf::from(text(&card, "worktree"));
    assert!(!task.join(".agents/shown").exists());
    assert!(task.join(".agents/prototype/api").is_dir());

    let body = format!(
        r#"{{"item":"{}","decision":0,"option":1}}"#,
        text(&both[1], "id")
    );
    let route = format!("POST /api/cards/{id}/drawing");
    assert_eq!(call_of_nobody(&board, &operator(), (&route, &body)).0, 200);
    until(&board, &id, |card| text(card, "planState") == "pending");
    assert!(folder.read("log").contains(r#"[["By day"]]"#));
    let built = board.flow.drawn(&board.flow.card(&id).unwrap());
    assert!(built.0.contains("List: By day") && built.0.contains("front end running"));
    let accept = format!("POST /api/cards/{id}/plan");
    let accepted = call(&board, &admin(), (&accept, r#"{"choice":"accept"}"#));
    assert_eq!(accepted.0, 200);
    waited(|| !task.join(".agents/prototype").exists());
    assert!(shelf.join(text(&found, "patch")).exists());
    board.stop();
}

#[test]
fn what_is_no_picture_makes_no_drawing_and_the_question_still_waits() {
    let Bench { folder, board } = bench("unprototyped");
    let id = asking(&board, "prototype broken");
    let card = board.flow.card(&id).unwrap().0;
    let last = items(&card)[1].clone();
    assert_eq!(last.get("input").unwrap().to_json(), r#"{"action":"show"}"#);
    let mut kinds = list(&card, "items").iter();
    assert!(kinds.any(|item| text(item, "text").contains("pictures of the prototype")));
    let mut asks = list(&card, "items").iter();
    let ask = asks.find(|item| text(item, "ask") == "question").unwrap();
    assert_eq!(text(ask, "drawing"), "");
    let shelf = folder.0.join("home/board/images").join(&id);
    assert!(!shelf.exists());
    board.stop();
}

const PATCH: &str = "diff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -1 +1,2 @@\n-one\n+two\n+read(\"prototype_1a2b3c4d\")\n";

fn picked(folder: &Scratch, board: &Board) -> String {
    folder.write("log.diff", PATCH);
    let id = started_as(folder, board, "prototype it");
    until(board, &id, |card| text(card, "state") == "waiting");
    let card = board.flow.card(&id).unwrap().0;
    let item = items(&card)[1].clone();
    let body = format!(
        r#"{{"item":"{}","decision":0,"option":1}}"#,
        text(&item, "id")
    );
    let route = format!("POST /api/cards/{id}/drawing");
    assert_eq!(call(board, &admin(), (&route, &body)).0, 200);
    until(board, &id, |card| text(card, "planState") == "pending");
    id
}

fn accepts(board: &Board, id: &str) {
    let route = format!("POST /api/cards/{id}/plan");
    let (status, _) = call(board, &admin(), (&route, r#"{"choice":"accept"}"#));
    assert_eq!(status, 200);
}

fn begun(folder: &Scratch) -> usize {
    folder
        .read("log")
        .matches("While planning, the person picked")
        .count()
}

fn says(board: &Board, id: &str, words: &str) {
    let route = format!("POST /api/cards/{id}/message");
    let body = format!(r#"{{"text":"{words}"}}"#);
    assert_eq!(call(board, &admin(), (&route, &body)).0, 200);
}

fn worktree(board: &Board, id: &str) -> std::path::PathBuf {
    let card = board.flow.card(id).unwrap();
    std::path::PathBuf::from(card.text("worktree"))
}

#[test]
fn the_build_begins_with_the_code_and_what_is_left_of_it_goes_back_twice_and_then_stops() {
    let Bench { folder, board } = bench("grafted");
    let id = picked(&folder, &board);
    let file = worktree(&board, &id).join("api/a.ts");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\n");
    accepts(&board, &id);
    waited(|| begun(&folder) == 1);
    let code = std::fs::read_to_string(&file).unwrap();
    assert!(code.starts_with("two\n"), "{code}");
    let log = folder.read("log");
    assert!(log.contains("List: By day") && log.contains("already in the worktree"));
    assert!(log.contains(r#""type":"image/png""#), "{log}");
    let card = board.flow.card(&id).unwrap();
    assert!(crate::drawing::picture(&card).is_some() && !crate::drawing::untold(&card));

    let card = until(&board, &id, |card| text(card, "state") == "failed");
    let last = list(&card, "items").last().unwrap();
    let left = "The prototype is still in the changes: api/a.ts";
    assert_eq!((text(last, "kind"), text(last, "text")), ("error", left));
    let sent = folder
        .read("log")
        .matches("is still in the changes")
        .count();
    assert_eq!((sent, begun(&folder)), (2, 1));
    assert_eq!(text(&card, "column"), "working");

    std::fs::write(&file, "two\n").unwrap();
    says(&board, &id, "go");
    until(&board, &id, |card| text(card, "column") == "review");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "two\n");
    board.stop();
}

#[test]
fn a_patch_that_does_not_fit_changes_nothing_and_is_given_to_read() {
    let Bench { folder, board } = bench("misfit");
    let id = picked(&folder, &board);
    let root = worktree(&board, &id);
    std::fs::write(root.join("api/a.ts"), "else\n").unwrap();
    accepts(&board, &id);
    waited(|| begun(&folder) == 1);
    assert_eq!(
        std::fs::read_to_string(root.join("api/a.ts")).unwrap(),
        "else\n"
    );
    let given = std::fs::read_to_string(root.join(".agents/prototype.diff"));
    assert_eq!(given.unwrap(), PATCH);
    assert!(folder.read("log").contains(".agents/prototype.diff"));
    board.stop();
}
