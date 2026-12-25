use super::{Bench, admin, asking, bench, call, call_of_nobody, operator, until, waited};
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
    assert!(built.contains("List: By day") && built.contains("front end running"));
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
