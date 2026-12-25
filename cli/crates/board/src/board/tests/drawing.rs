use super::{
    Bench, admin, approver, asking, bench, call, call_of_nobody, kinds, operator, person,
    restarted, until, waited,
};
use crate::Board;
use crate::testing::Scratch;
use crate::value::{list, set, text, within};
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

fn replies(folder: &Scratch) -> Vec<(i64, String)> {
    let log = folder.read("log");
    let lines = log.lines().filter_map(|line| json::parse(line).ok());
    let reply = |line: Value| {
        let answers = line.get("answers")?.to_json();
        Some((crate::value::whole(&line, "id")?, answers))
    };
    lines.filter_map(reply).collect()
}

fn replied(folder: &Scratch, wanted: &[(i64, &str)]) {
    waited(|| replies(folder).len() >= wanted.len());
    let told = replies(folder);
    let told: Vec<(i64, &str)> = told.iter().map(|(id, each)| (*id, each.as_str())).collect();
    assert_eq!(told, wanted);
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
    replied(&folder, &[]);
    assert_eq!(picking(&board, &id, (0, 0)).0, 200);
    assert_eq!(picking(&board, &id, (0, 1)).0, 200);
    assert_eq!(picking(&board, &id, (1, 0)).0, 200);
    replied(&folder, &[(5, r#"[["By day"],["Tabs"]]"#)]);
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
    assert!(built.0.contains("List: By day\nFilter: Search"));
    assert!(built.0.contains("<main><b></b><ol></ol></main>"));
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
    replied(&folder, &[(5, r#"[["By day"],["with photos"]]"#)]);
    let card = until(&board, &id, |card| text(card, "planState") == "pending");
    let mut items = list(&card, "items").iter();
    assert!(items.any(|item| text(item, "kind") == "user" && text(item, "text") == "with photos"));
    assert_eq!(picks(&card), "[1,null]");
    let accepted = call(&board, &admin(), (&accept, r#"{"choice":"accept"}"#));
    assert_eq!(accepted.0, 200);
    board.stop();
}

fn asked(card: &Value, number: i64) -> Option<Value> {
    let mut items = list(card, "items").iter();
    let found = items.find(|item| {
        text(item, "ask") == "question" && crate::value::whole(item, "asked") == Some(number)
    });
    found.cloned()
}

fn twofold(board: &Board) -> String {
    let id = asking(board, "sketch twofold");
    until(board, &id, |card| asked(card, 6).is_some());
    id
}

fn status(board: &Board, id: &str, number: i64) -> String {
    let ask = asked(&board.flow.card(id).unwrap().0, number).unwrap();
    text(&ask, "status").to_string()
}

#[test]
fn a_question_asked_beside_a_drawing_stays_apart_and_each_answer_reaches_its_own() {
    let Bench { folder, board } = bench("twofold");
    let id = twofold(&board);
    let card = board.flow.card(&id).unwrap().0;
    let held = |number: i64| text(&asked(&card, number).unwrap(), "drawing").to_string();
    assert_eq!(held(5), text(&drawn(&card), "id"));
    assert_eq!(held(6), "");
    assert_eq!(picking(&board, &id, (0, 1)).0, 200);
    assert_eq!(picking(&board, &id, (1, 0)).0, 200);
    replied(&folder, &[(5, r#"[["By day"],["Tabs"]]"#)]);
    assert_eq!(status(&board, &id, 5), "answered");
    assert_eq!(status(&board, &id, 6), "pending");
    let route = format!("POST /api/cards/{id}/answer");
    let body = r#"{"asked":6,"answers":[["blue"]]}"#;
    assert_eq!(call_of_nobody(&board, &approver(), (&route, body)).0, 200);
    replied(
        &folder,
        &[(5, r#"[["By day"],["Tabs"]]"#), (6, r#"[["blue"]]"#)],
    );
    assert_eq!(status(&board, &id, 6), "answered");
    board.stop();
}

fn early(board: &Board, picks: &[(usize, usize)]) -> String {
    let body = r#"{"title":"sketch early","start":true}"#;
    let (_, made) = call(board, &admin(), ("POST /api/cards", body));
    let id = text(&made, "id").to_string();
    let card = until(board, &id, |card| {
        let mut items = list(card, "items").iter();
        items.any(|item| text(item, "name") == "DrawScreen")
    });
    let item = text(&drawn(&card), "id").to_string();
    let route = format!("POST /api/cards/{id}/drawing");
    for (decision, option) in picks {
        let body = format!(r#"{{"item":"{item}","decision":{decision},"option":{option}}}"#);
        assert_eq!(call_of_nobody(board, &operator(), (&route, &body)).0, 200);
    }
    assert!(asked(&board.flow.card(&id).unwrap().0, 5).is_none());
    id
}

#[test]
fn a_drawing_picked_whole_before_its_question_comes_answers_it_at_once() {
    let Bench { folder, board } = bench("early");
    let id = early(&board, &[(0, 0), (1, 0), (0, 1)]);
    folder.write("log.go", "");
    until(&board, &id, |card| asked(card, 5).is_some());
    waited(|| status(&board, &id, 5) == "answered");
    replied(&folder, &[(5, r#"[["By day"],["Tabs"]]"#)]);
    let card = until(&board, &id, |card| text(card, "planState") == "pending");
    assert_eq!(picks(&card), "[1,0]");
    assert!(!kinds(&card)[1..].contains(&"user"), "{:?}", kinds(&card));
    assert!(!folder.read("log").contains("List: "));
    board.stop();
}

fn both_ended(board: &Board, id: &str) -> Value {
    let card = until(board, id, |card| text(card, "planState") == "pending");
    let items = list(&card, "items").iter();
    let drawings = items.filter(|item| text(item, "name") == "DrawScreen");
    let ended: Vec<(&str, &str)> = drawings
        .map(|item| (text(item, "call"), text(item, "status")))
        .collect();
    assert_eq!(ended, [("d1", "done"), ("d2", "done")]);
    card
}

#[test]
fn an_option_changed_in_a_decision_the_agent_had_settled_goes_with_the_answer() {
    for title in ["redrawn early", "redrawn late"] {
        let Bench { folder, board } = bench(&title.replace(' ', "-"));
        let body = format!(r#"{{"title":"{title}","start":true}}"#);
        let (_, made) = call(&board, &admin(), ("POST /api/cards", &body));
        let id = text(&made, "id").to_string();
        let last = |card: &Value| {
            let mut items = list(card, "items").iter().rev();
            let item = items.find(|item| text(item, "name") == "DrawScreen");
            item.filter(|item| text(item, "call") == "d2").cloned()
        };
        let late = title.ends_with("late");
        let card = until(&board, &id, |card| {
            last(card).is_some() && (!late || asked(card, 5).is_some())
        });
        let input = last(&card).unwrap().get("input").cloned().unwrap();
        assert_eq!(input.get("picks").unwrap().to_json(), "[0,null]");
        let item = text(&last(&card).unwrap(), "id").to_string();
        let route = format!("POST /api/cards/{id}/drawing");
        for decision in [0, 1] {
            let option = 1 - decision;
            let body = format!(r#"{{"item":"{item}","decision":{decision},"option":{option}}}"#);
            assert_eq!(call_of_nobody(&board, &operator(), (&route, &body)).0, 200);
        }
        folder.write("log.go", "");
        replied(&folder, &[(5, r#"[["Tabs"],["List","Table"]]"#)]);
        let card = both_ended(&board, &id);
        let input = last(&card).unwrap().get("input").cloned().unwrap();
        assert_eq!(input.get("picks").unwrap().to_json(), "[1,0]");
        board.stop();
    }
}

#[test]
fn a_drawing_left_without_an_answer_tells_the_agent_of_no_option_changed_in_it() {
    for (name, body) in [
        ("dismissed", r#"{"asked":5,"dismiss":true}"#),
        ("empty", r#"{"asked":5,"answers":[[]]}"#),
    ] {
        let Bench { folder, board } = bench(&format!("redrawn-{name}"));
        let made = r#"{"title":"redrawn late","start":true}"#;
        let (_, made) = call(&board, &admin(), ("POST /api/cards", made));
        let id = text(&made, "id").to_string();
        let card = until(&board, &id, |card| asked(card, 5).is_some());
        let item = text(&asked(&card, 5).unwrap(), "drawing").to_string();
        let change = format!(r#"{{"item":"{item}","decision":0,"option":1}}"#);
        let route = format!("POST /api/cards/{id}/drawing");
        assert_eq!(
            call_of_nobody(&board, &operator(), (&route, &change)).0,
            200
        );
        let route = format!("POST /api/cards/{id}/answer");
        assert_eq!(call_of_nobody(&board, &operator(), (&route, body)).0, 200);
        replied(&folder, &[(5, "[[]]")]);
        both_ended(&board, &id);
        board.stop();
    }
}

#[test]
fn a_drawing_picked_in_part_before_its_question_comes_still_waits_for_the_rest() {
    let Bench { folder, board } = bench("early-part");
    let id = early(&board, &[(0, 1)]);
    folder.write("log.go", "");
    until(&board, &id, |card| text(card, "state") == "waiting");
    assert_eq!(status(&board, &id, 5), "pending");
    assert_eq!(picking(&board, &id, (1, 0)).0, 200);
    replied(&folder, &[(5, r#"[["By day"],["Tabs"]]"#)]);
    board.stop();
}

fn repick(board: &Board, id: &str, picks: &str) {
    let kept = json::parse(picks).unwrap();
    let store = &board.flow.store;
    store.edit(id, |card| {
        card.items_with(|items| {
            let mut own = items.iter_mut();
            let drawing = own.find(|item| text(item, "name") == "DrawScreen");
            let input = within(drawing.unwrap(), "input").unwrap();
            set(input, "picks", kept);
        });
    });
}

#[test]
fn an_answer_the_board_gives_carries_a_pick_changed_since_it_read_the_card() {
    let Bench { folder, board } = bench("stale");
    let id = asking(&board, "sketch");
    repick(&board, &id, "[0,0]");
    let read = board.flow.card(&id).unwrap();
    let mut ask = asked(&read.0, 5).unwrap();
    set(&mut ask, "picked", Value::Bool(true));
    repick(&board, &id, "[1,0]");
    assert!(board.flow.picked(&read, (5, &ask)));
    replied(&folder, &[(5, r#"[["By day"],["Tabs"]]"#)]);
    let card = until(&board, &id, |card| text(card, "planState") == "pending");
    assert_eq!(picks(&card), "[1,0]");
    let said = asked(&card, 5).unwrap();
    assert_eq!(text(&said, "answer"), "List: By day\nFilter: Tabs");
    board.stop();
}

#[test]
fn a_pick_is_confirmed_only_once_the_answer_that_carries_it_has_left() {
    for left in [true, false] {
        let Bench { folder: _f, board } = bench(&format!("leaving-{left}"));
        let id = asking(&board, "sketch");
        repick(&board, &id, "[1,0]");
        let ask = asked(&board.flow.card(&id).unwrap().0, 5).unwrap();
        let item = text(&ask, "id");
        let store = &board.flow.store;
        store.edit(&id, |card| {
            assert!(card.mark(item, "answered", None));
            card.sign(item, vec![("picks", json::parse("[1,0]").unwrap())]);
        });
        let told = std::thread::scope(|scope| {
            let told = scope.spawn(|| board.flow.confirmed(&id, &ask, (0, 1)));
            std::thread::sleep(std::time::Duration::from_millis(60));
            store.edit(&id, |card| match left {
                true => card.sign(item, vec![("settled", Value::Number(1.0))]),
                false => assert!(card.mark(item, "expired", None)),
            });
            told.join().unwrap()
        });
        assert_eq!(told, left);
        board.stop();
    }
}

fn picking_from(
    (board, read): (&Board, &crate::card::Card),
    who: &crate::Person,
    (decision, option): (usize, usize),
) -> Result<Value, crate::routes::Refused> {
    let item = drawn(&read.0);
    let item = text(&item, "id");
    let body = format!(r#"{{"item":"{item}","decision":{decision},"option":{option}}}"#);
    let call = crate::routes::Call {
        route: "POST /api/cards/:id/drawing",
        id: read.id(),
        query: "",
        body: json::parse(&body).unwrap(),
        person: who,
    };
    board.drawing_call(&call, read)
}

#[test]
fn the_same_pick_again_waits_for_the_answer_being_sent() {
    let whole = [true, false].map(|left| (left, "[1,0]"));
    let part = [true, false].map(|left| (left, "[1,null]"));
    for (left, kept) in whole.into_iter().chain(part) {
        let Bench { folder: _f, board } = bench(&format!("again-{left}-{}", kept.len()));
        let id = asking(&board, "sketch");
        repick(&board, &id, kept);
        let ask = asked(&board.flow.card(&id).unwrap().0, 5).unwrap();
        let item = text(&ask, "id");
        let store = &board.flow.store;
        store.edit(&id, |card| {
            assert!(card.mark(item, "answered", None));
            card.sign(item, vec![("picks", json::parse(kept).unwrap())]);
        });
        let now = board.flow.card(&id).unwrap();
        let told = std::thread::scope(|scope| {
            let told = scope.spawn(|| picking_from((&board, &now), &operator(), (0, 1)));
            std::thread::sleep(std::time::Duration::from_millis(60));
            store.edit(&id, |card| match left {
                true => card.sign(item, vec![("settled", Value::Number(1.0))]),
                false => assert!(card.mark(item, "expired", None)),
            });
            told.join().unwrap()
        });
        assert_eq!(told.is_ok(), left, "{kept}");
        board.stop();
    }
}

#[test]
fn the_same_pick_again_answers_a_question_nobody_has_answered() {
    let Bench { folder, board } = bench("again-pending");
    let id = asking(&board, "sketch");
    repick(&board, &id, "[1,0]");
    assert_eq!(picking(&board, &id, (0, 1)).0, 200);
    replied(&folder, &[(5, r#"[["By day"],["Tabs"]]"#)]);
    board.stop();
}

#[test]
fn a_pick_another_one_replaced_before_the_answer_left_is_not_confirmed() {
    for (chosen, told) in [((0, 0), 409), ((0, 1), 200)] {
        let Bench { folder, board } = bench(&format!("replaced-{told}"));
        let id = asking(&board, "sketch");
        repick(&board, &id, "[1,0]");
        let ask = asked(&board.flow.card(&id).unwrap().0, 5).unwrap();
        let call = crate::routes::Call {
            route: "POST /api/cards/:id/drawing",
            id: &id,
            query: "",
            body: Value::Null,
            person: &operator(),
        };
        let done = board.sends(&call, &ask, chosen);
        assert_eq!(done.map_or_else(|why| why.0, |_| 200), told);
        replied(&folder, &[(5, r#"[["By day"],["Tabs"]]"#)]);
        board.stop();
    }
}

#[test]
fn a_last_pick_whose_message_is_refused_leaves_the_question_open_to_try_again() {
    let Bench { folder, board } = bench("refused");
    let id = asking(&board, "sketch");
    assert_eq!(picking(&board, &id, (0, 1)).0, 200);
    let board = restarted(&folder, board);
    let model = |name: &str| board.flow.store.edit(&id, |card| card.say("model", name));
    let picked = || {
        let now = board.flow.card(&id).unwrap();
        picking_from((&board, &now), &operator(), (1, 0)).map_or_else(|why| why.0, |_| 200)
    };
    let held = board.flow.card(&id).unwrap().text("model").to_string();
    model("");
    assert_eq!(picked(), 400);
    assert_eq!(status(&board, &id, 5), "pending");
    let ask = asked(&board.flow.card(&id).unwrap().0, 5).unwrap();
    assert!(ask.get("settled").is_none());
    model(&held);
    assert_eq!(picked(), 200);
    waited(|| folder.read("log").contains("List: By day\nFilter: Tabs"));
    let ask = asked(&board.flow.card(&id).unwrap().0, 5).unwrap();
    assert_eq!(text(&ask, "status"), "answered");
    assert!(ask.get("settled").is_some());
    board.stop();
}

#[test]
fn the_message_that_wakes_the_agent_says_the_picks_the_drawing_holds_by_then() {
    for (chosen, told) in [((0, 0), 409), ((0, 1), 200)] {
        let Bench { folder, board } = bench(&format!("woken-{told}"));
        let id = asking(&board, "sketch");
        assert_eq!(picking(&board, &id, (0, 0)).0, 200);
        let board = restarted(&folder, board);
        let ask = asked(&board.flow.card(&id).unwrap().0, 5).unwrap();
        repick(&board, &id, "[1,0]");
        let now = board.flow.card(&id).unwrap();
        let call = crate::routes::Call {
            route: "POST /api/cards/:id/drawing",
            id: &id,
            query: "",
            body: Value::Null,
            person: &operator(),
        };
        let done = board.wakes(&call, (&now, &ask), chosen);
        let done = done.unwrap().map_or_else(|why| why.0, |_| 200);
        waited(|| folder.read("log").contains("\nFilter: Tabs"));
        let log = folder.read("log");
        assert!(log.contains("List: By day\nFilter: Tabs"));
        assert!(!log.contains("List: Table"), "{log}");
        assert_eq!(done, told);
        board.stop();
    }
}

#[test]
fn a_drawing_replaced_or_being_built_since_the_card_was_read_takes_no_pick() {
    for built in [true, false] {
        let Bench { folder: _f, board } = bench(&format!("since-{built}"));
        let id = asking(&board, "sketch");
        let read = board.flow.card(&id).unwrap();
        board.flow.store.edit(&id, |card| match built {
            true => {
                card.say("column", "working");
                card.say("planState", "accepted");
            }
            false => {
                let mut next = drawn(&card.0);
                set(&mut next, "id", Value::String("next".to_string()));
                card.push(next);
            }
        });
        let told = picking_from((&board, &read), &operator(), (0, 1));
        assert_eq!(told.map_or_else(|why| why.0, |_| 200), 409, "{built}");
        let card = board.flow.card(&id).unwrap();
        assert_eq!(picks(&card.0), "[null,null]", "{built}");
        board.stop();
    }
}

#[test]
fn a_pick_that_resumes_the_task_is_sent_before_another_one_replaces_it() {
    let Bench { folder, board } = bench("in-turns");
    let id = asking(&board, "sketch");
    repick(&board, &id, "[1,0]");
    board.flow.store.put(&id);
    let board = restarted(&folder, board);
    let read = board.flow.card(&id).unwrap();
    let kept = || picks(&board.flow.card(&id).unwrap().0);
    let pick = |option: usize| picking_from((&board, &read), &operator(), (0, option)).is_ok();
    std::thread::scope(|scope| {
        let sent = board.flow.runner.sending.alone(&id, || {
            let first = scope.spawn(|| pick(0));
            waited(|| kept() == "[0,0]");
            let second = scope.spawn(|| pick(1));
            std::thread::sleep(std::time::Duration::from_millis(200));
            (kept(), first, second)
        });
        let (held, first, second) = sent;
        assert!(first.join().unwrap() && second.join().unwrap());
        assert_eq!(held, "[0,0]");
    });
    assert_eq!(kept(), "[1,0]");
    board.stop();
}

#[test]
fn an_approver_changes_nothing_in_a_drawing_answered_since_the_card_was_read() {
    let Bench { folder, board } = bench("late-approver");
    let id = asking(&board, "sketch");
    let read = board.flow.card(&id).unwrap();
    assert_eq!(picking(&board, &id, (0, 1)).0, 200);
    assert_eq!(picking(&board, &id, (1, 0)).0, 200);
    replied(&folder, &[(5, r#"[["By day"],["Tabs"]]"#)]);
    let told = picking_from((&board, &read), &approver(), (0, 0));
    assert_eq!(told.unwrap_err().0, 403);
    assert_eq!(picks(&board.flow.card(&id).unwrap().0), "[1,0]");
    assert!(!folder.read("log").contains("List: Table"));
    board.stop();
}

#[test]
fn an_option_changed_after_the_question_expired_wakes_the_agent_with_it() {
    for late in [false, true] {
        let Bench { folder, board } = bench(&format!("wakes-{late}"));
        let id = asking(&board, "sketch");
        repick(&board, &id, "[1,0]");
        let read = board.flow.card(&id).unwrap();
        board.flow.store.put(&id);
        let board = restarted(&folder, board);
        assert_eq!(status(&board, &id, 5), "expired");
        let now = board.flow.card(&id).unwrap();
        let read = if late { read } else { now };
        let told = picking_from((&board, &read), &operator(), (0, 0));
        assert!(told.is_ok(), "{late}");
        waited(|| folder.read("log").contains("List: Table"));
        assert_eq!(status(&board, &id, 5), "expired");
        board.stop();
    }
}

#[test]
fn an_option_whose_message_is_refused_after_the_question_expired_can_be_picked_again() {
    let Bench { folder, board } = bench("refused-late");
    let id = asking(&board, "sketch");
    repick(&board, &id, "[1,0]");
    board.flow.store.put(&id);
    let board = restarted(&folder, board);
    let model = |name: &str| board.flow.store.edit(&id, |card| card.say("model", name));
    let picked = || {
        let now = board.flow.card(&id).unwrap();
        picking_from((&board, &now), &operator(), (0, 0)).map_or_else(|why| why.0, |_| 200)
    };
    let held = board.flow.card(&id).unwrap().text("model").to_string();
    model("");
    assert_eq!([picked(), picked()], [400; 2]);
    assert_eq!(picks(&board.flow.card(&id).unwrap().0), "[1,0]");
    model(&held);
    assert_eq!(picked(), 200);
    waited(|| folder.read("log").contains("List: Table"));
    assert_eq!(picks(&board.flow.card(&id).unwrap().0), "[0,0]");
    board.stop();
}

fn unheard(board: &Board, id: &str, work: impl FnOnce()) {
    let input = |given| {
        let mut live = board.flow.runner.live();
        std::mem::replace(&mut live.get_mut(id).unwrap().input, given)
    };
    let held = input(None);
    work();
    input(held);
}

#[test]
fn a_last_pick_whose_answer_never_left_is_sent_when_picked_again() {
    for whole in [false, true] {
        let Bench { folder, board } = bench(&format!("unheard-{whole}"));
        let id = asking(&board, "sketch");
        repick(&board, &id, if whole { "[1,0]" } else { "[1,null]" });
        let picked = || {
            let now = board.flow.card(&id).unwrap();
            picking_from((&board, &now), &operator(), (1, 0)).map_or_else(|why| why.0, |_| 200)
        };
        unheard(&board, &id, || assert_ne!(picked(), 200));
        assert_eq!(status(&board, &id, 5), "expired");
        assert_eq!(picks(&board.flow.card(&id).unwrap().0), "[1,null]");
        assert_eq!(picked(), 200);
        waited(|| folder.read("log").contains("List: By day\nFilter: Tabs"));
        board.stop();
    }
}

#[test]
fn picks_made_before_the_question_whose_answer_never_left_can_be_sent_again() {
    let Bench { folder, board } = bench("early-unheard");
    let id = early(&board, &[(0, 1), (1, 0)]);
    unheard(&board, &id, || {
        folder.write("log.go", "");
        waited(|| {
            let card = board.flow.card(&id).unwrap();
            asked(&card.0, 5).is_some_and(|ask| text(&ask, "status") == "expired")
        });
        waited(|| picks(&board.flow.card(&id).unwrap().0) == "[1,null]");
    });
    board.flow.runner.live().get_mut(&id).unwrap().input = None;
    waited(|| !board.flow.runner.alive(&id));
    let now = board.flow.card(&id).unwrap();
    assert!(picking_from((&board, &now), &operator(), (1, 0)).is_ok());
    waited(|| folder.read("log").contains("List: By day\nFilter: Tabs"));
    board.stop();
}

#[test]
fn words_are_no_idea_for_the_drawing_when_another_question_came_since_the_card_was_read() {
    let Bench { folder, board } = bench("came-since");
    let id = twofold(&board);
    let mut read = board.flow.card(&id).unwrap();
    read.items_with(|items| {
        items.retain(|item| item.get("asked").and_then(Value::as_f64) != Some(6.0));
    });
    let call = crate::routes::Call {
        route: "POST /api/cards/:id/message",
        id: &id,
        query: "",
        body: Value::Null,
        person: &operator(),
    };
    assert!(!board.redraws(&call, &read, "with photos"));
    assert_eq!([5, 6].map(|own| status(&board, &id, own)), ["pending"; 2]);
    replied(&folder, &[]);
    board.stop();
}

#[test]
fn an_answer_that_comes_after_its_question_expired_is_refused_and_never_sent() {
    let Bench { folder, board } = bench("expired");
    let id = asking(&board, "sketch");
    let ask = asked(&board.flow.card(&id).unwrap().0, 5).unwrap();
    let body = json::parse(r#"{"answers":[["By day"],["Tabs"]]}"#).unwrap();
    let given = crate::asks::answered(&ask, &body).unwrap();
    let store = &board.flow.store;
    store.edit(&id, |card| card.mark(text(&ask, "id"), "expired", None));
    let told = board.flow.settle(&admin(), &id, (&ask, given));
    assert_eq!(told, Err(crate::review::GONE.to_string()));
    assert_eq!(status(&board, &id, 5), "expired");
    replied(&folder, &[]);
    board.stop();
}

#[test]
fn a_question_equal_to_the_drawing_s_own_and_asked_first_never_takes_its_place() {
    let Bench { folder, board } = bench("twin");
    let id = asking(&board, "sketch twin");
    let card = until(&board, &id, |card| asked(card, 5).is_some());
    let held = |number: i64| text(&asked(&card, number).unwrap(), "drawing").to_string();
    assert_eq!(held(4), "");
    assert_eq!(held(5), text(&drawn(&card), "id"));
    assert_eq!(picking(&board, &id, (0, 1)).0, 200);
    assert_eq!(picking(&board, &id, (1, 0)).0, 200);
    replied(&folder, &[(5, r#"[["By day"],["Tabs"]]"#)]);
    assert_eq!(status(&board, &id, 5), "answered");
    assert_eq!(status(&board, &id, 4), "pending");
    board.stop();
}

#[test]
fn a_drawing_keeps_what_the_agent_asks_apart_from_what_it_settled() {
    let Bench {
        folder: _folder,
        board,
    } = bench("settled");
    let id = asking(&board, "sketch it");
    let asks = |card: &Value| list(drawn(card).get("input").unwrap(), "asks").to_vec();
    let named = |names: &[&str]| -> Vec<Value> {
        let names = names.iter();
        names.map(|name| Value::String(name.to_string())).collect()
    };
    let first = board.flow.card(&id).unwrap().0;
    assert_eq!(asks(&first), named(&["List", "Filter"]));
    let again = r#"{"type":"tool_use","id":"d2","name":"DrawScreen","input":{"screen":"<main>{{Filter}}{{List}}</main>","width":1280,"height":800,"decisions":[{"name":"List","options":[{"name":"By day","html":"<ol></ol>"}]},{"name":"Filter","options":[{"name":"Tabs","html":"<nav></nav>"},{"name":"Search","html":"<b></b>"}]}]}}"#;
    let again = crate::testing::parsed(again);
    let told = board.flow.draws(&id, &again).unwrap();
    let input = told.get("input").unwrap();
    assert_eq!(list(&list(input, "decisions")[0], "options").len(), 2);
    assert_eq!(list(input, "asks"), named(&["Filter"]));
    board.stop();
}

#[test]
fn words_typed_with_another_question_in_front_are_not_an_idea_for_the_drawing() {
    let Bench { folder, board } = bench("in-front");
    let id = twofold(&board);
    let say = format!("POST /api/cards/{id}/message");
    let early = r#"{"text":"hold the thought"}"#;
    assert_eq!(call_of_nobody(&board, &operator(), (&say, early)).0, 200);
    waited(|| folder.read("log").contains("hold the thought"));
    replied(&folder, &[]);
    assert_eq!(
        [5, 6].map(|asked| status(&board, &id, asked)),
        ["expired"; 2]
    );
    let input = drawn(&board.flow.card(&id).unwrap().0);
    let input = input.get("input").unwrap();
    assert!(input.get("left").is_none(), "{}", input.to_json());
    let id = twofold(&board);
    let say = format!("POST /api/cards/{id}/message");
    let route = format!("POST /api/cards/{id}/answer");
    let body = r#"{"asked":6,"answers":[["red"]]}"#;
    assert_eq!(call_of_nobody(&board, &approver(), (&route, body)).0, 200);
    let words = r#"{"text":"with photos"}"#;
    assert_eq!(call_of_nobody(&board, &operator(), (&say, words)).0, 200);
    replied(
        &folder,
        &[(6, r#"[["red"]]"#), (5, r#"[["with photos"],[]]"#)],
    );
    board.stop();
}

#[test]
fn a_task_stuck_on_a_drawing_already_picked_is_let_go_by_a_restart() {
    let Bench { folder, board } = bench("stuck");
    let id = asking(&board, "sketch it");
    let whole = |items: &mut Vec<Value>| {
        let text = Value::Array(items.clone()).to_json();
        let picked = crate::testing::parsed(&text.replace("[null,null]", "[1,0]"));
        *items = picked.as_array().unwrap().to_vec();
    };
    board.flow.store.edit(&id, |card| card.items_with(whole));
    assert_eq!(picks(&board.flow.card(&id).unwrap().0), "[1,0]");
    let board = restarted(&folder, board);
    assert!(board.flow.card(&id).unwrap().is("state", "failed"));
    assert_eq!(status(&board, &id, 5), "expired");
    let say = format!("POST /api/cards/{id}/message");
    let words = r#"{"text":"go on"}"#;
    assert_eq!(call_of_nobody(&board, &operator(), (&say, words)).0, 200);
    until(&board, &id, |card| kinds(card).contains(&"result"));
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
