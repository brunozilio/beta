use super::{
    Bench, admin, approver, asking, bench, call, call_of_nobody, operator, person, restarted,
    until, waited,
};
use crate::Board;
use crate::value::{list, text};
use access::Role;
use json::Value;

fn drawn(card: &Value) -> Value {
    let mut items = list(card, "items").iter();
    let found = items.find(|item| text(item, "name") == "DrawScreen");
    found.unwrap().clone()
}

fn picks(card: &Value) -> String {
    let drawn = drawn(card);
    drawn.get("input").unwrap().get("picks").unwrap().to_json()
}

fn picking(board: &Board, id: &str, (decision, option): (usize, usize)) -> (u16, Value) {
    let item = drawn(&board.flow.card(id).unwrap().0);
    let item = text(&item, "id").to_string();
    let body = format!(r#"{{"item":"{item}","decision":{decision},"option":{option}}}"#);
    let route = format!("POST /api/cards/{id}/drawing");
    call_of_nobody(board, &approver(), (&route, &body))
}

#[test]
fn a_drawing_is_kept_apart_from_the_card_and_read_only_by_who_sees_the_task() {
    let Bench { folder, board } = bench("sketched");
    let id = asking(&board, "sketch it");
    let card = board.flow.card(&id).unwrap().0;
    assert!(!card.to_json().contains("<table>"));
    let input = drawn(&card).get("input").unwrap().clone();
    let name = text(&input, "drawing").to_string();
    assert_eq!(picks(&card), "[null,null]");
    let route = format!("GET /api/cards/{id}/drawing?name={name}");
    let (status, found) = call(&board, &person("bia", Role::Viewer, false), (&route, ""));
    assert_eq!(
        (status, text(&found, "screen")),
        (200, "<main>{{Filter}}{{List}}</main>")
    );
    assert_eq!(
        call(&board, &person("eva", Role::Viewer, true), (&route, "")).0,
        404
    );
    for wrong in ["..%2Fcards.json", "0.json", ""] {
        let route = format!("GET /api/cards/{id}/drawing?name={wrong}");
        assert_eq!(call(&board, &admin(), (&route, "")).0, 404, "{wrong}");
    }
    assert!(
        folder
            .0
            .join("home/board/images")
            .join(&id)
            .join(&name)
            .exists()
    );
    board.stop();
}

#[test]
fn each_pick_is_kept_and_the_last_one_answers_the_agent() {
    let Bench { folder, board } = bench("picked");
    let id = asking(&board, "sketch it");
    assert_eq!(picking(&board, &id, (0, 7)).0, 400);
    assert_eq!(picking(&board, &id, (9, 0)).0, 400);
    assert_eq!(picking(&board, &id, (0, 1)).0, 200);
    assert_eq!(picks(&board.flow.card(&id).unwrap().0), "[1,null]");
    assert!(!folder.read("log").contains(r#""answers":"#));
    assert_eq!(picking(&board, &id, (0, 0)).0, 200);
    assert_eq!(picking(&board, &id, (0, 1)).0, 200);
    assert_eq!(picking(&board, &id, (1, 0)).0, 200);
    waited(|| {
        folder
            .read("log")
            .contains(r#""answers":[["By day"],["Tabs"]]"#)
    });
    let card = until(&board, &id, |card| text(card, "planState") == "pending");
    assert_eq!(picks(&card), "[1,0]");
    assert_eq!(picking(&board, &id, (1, 1)).0, 403);
    let body = format!(
        r#"{{"item":"{}","decision":1,"option":1}}"#,
        text(&drawn(&card), "id")
    );
    let route = format!("POST /api/cards/{id}/drawing");
    assert_eq!(call_of_nobody(&board, &operator(), (&route, &body)).0, 200);
    waited(|| folder.read("log").contains("Filter: Search"));
    assert_eq!(picks(&board.flow.card(&id).unwrap().0), "[1,1]");
    let built = board.flow.drawn(&board.flow.card(&id).unwrap());
    assert!(built.contains("List: By day\nFilter: Search"));
    assert!(built.contains("<main><b></b><ol></ol></main>"));
    board.stop();
}

#[test]
fn another_idea_typed_goes_to_the_agent_with_what_was_picked_and_frees_the_plan() {
    let Bench { folder, board } = bench("another");
    let id = asking(&board, "sketch it");
    picking(&board, &id, (0, 1));
    let accept = format!("POST /api/cards/{id}/plan");
    assert!(crate::drawing::open(&board.flow.card(&id).unwrap()));
    let say = format!("POST /api/cards/{id}/message");
    let words = r#"{"text":"with photos"}"#;
    assert_eq!(call_of_nobody(&board, &approver(), (&say, words)).0, 403);
    assert_eq!(call_of_nobody(&board, &operator(), (&say, words)).0, 200);
    waited(|| {
        let log = folder.read("log");
        log.contains(r#""answers":[["By day"],["with photos"]]"#)
    });
    let card = until(&board, &id, |card| text(card, "planState") == "pending");
    let mut items = list(&card, "items").iter();
    assert!(items.any(|item| text(item, "kind") == "user" && text(item, "text") == "with photos"));
    assert_eq!(picks(&card), "[1,null]");
    let accepted = call(&board, &admin(), (&accept, r#"{"choice":"accept"}"#));
    assert_eq!(accepted.0, 200);
    board.stop();
}

#[test]
fn picks_outlive_a_restart_and_the_last_one_wakes_the_agent() {
    let Bench { folder, board } = bench("outlived");
    let id = asking(&board, "sketch it");
    picking(&board, &id, (0, 1));
    let board = restarted(&folder, board);
    let card = board.flow.card(&id).unwrap();
    assert_eq!(picks(&card.0), "[1,null]");
    assert!(crate::drawing::open(&card) && card.is("state", "waiting"));
    assert!(
        !card
            .items()
            .iter()
            .any(|item| text(item, "kind") == "error")
    );
    board
        .flow
        .store
        .edit(&id, |card| card.say("planState", "pending"));
    let plan = format!("POST /api/cards/{id}/plan");
    let (status, why) = call(&board, &admin(), (&plan, r#"{"choice":"accept"}"#));
    assert!(status >= 400 && text(&why, "error").contains("still open"));
    board
        .flow
        .store
        .edit(&id, |card| card.say("planState", "none"));
    let item = text(&drawn(&card.0), "id").to_string();
    let body = format!(r#"{{"item":"{item}","decision":1,"option":0}}"#);
    let route = format!("POST /api/cards/{id}/drawing");
    assert_eq!(call_of_nobody(&board, &operator(), (&route, &body)).0, 200);
    waited(|| folder.read("log").contains("List: By day\nFilter: Tabs"));
    board.stop();
}

#[test]
fn another_idea_typed_after_a_restart_puts_the_drawing_aside() {
    let Bench { folder, board } = bench("asided");
    let id = asking(&board, "sketch it");
    let board = restarted(&folder, board);
    let say = format!("POST /api/cards/{id}/message");
    let words = r#"{"text":"none of them"}"#;
    assert_eq!(call_of_nobody(&board, &operator(), (&say, words)).0, 200);
    waited(|| folder.read("log").contains("none of them"));
    let card = board.flow.card(&id).unwrap().0;
    let input = drawn(&card).get("input").unwrap().clone();
    assert_eq!(picks(&card), "[null,null]");
    assert_eq!(input.get("left"), Some(&Value::Bool(true)));
    board.stop();
}
