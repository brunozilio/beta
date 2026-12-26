use super::{Bench, admin, bench, call, person, until, waited};
use crate::Board;
use crate::catalog::{self, Effect, Group};
use crate::people::Person;
use crate::value::{list, object, string, text};
use access::Role;
use json::Value;

fn made(board: &Board, who: &Person, title: &str) -> String {
    let body = object(vec![("title", string(title))]).to_json();
    let (status, card) = call(board, who, ("POST /api/cards", &body));
    assert_eq!(status, 200, "{}", card.to_json());
    text(&card, "id").to_string()
}

fn asks(board: &Board, id: &str, by: &Person) {
    let change = |card: &mut crate::card::Card| crate::interrupted::asked_by(card, by);
    board.flow.store.change(id, change);
}

fn consult(board: &Board, id: &str, asked: (&str, &str, &str)) -> Result<Value, String> {
    let (kind, tool, given) = asked;
    let event = object(vec![
        ("kind", string(kind)),
        ("tool", string(tool)),
        ("arguments", json::parse(given).unwrap()),
    ]);
    board.consult(id, &event)
}

fn names(told: &Value) -> Vec<&str> {
    let all = told.as_array().unwrap().iter();
    all.map(|tool| text(tool, "name")).collect()
}

#[test]
fn a_task_s_agent_asks_the_board_in_its_own_session_and_hears_the_answer() {
    let Bench { folder, board } = bench("consulted");
    let body = r#"{"title":"consult the board","start":true}"#;
    let (_, card) = call(&board, &admin(), ("POST /api/cards", body));
    let id = text(&card, "id").to_string();
    waited(|| folder.read("log").contains(r#""told":{"total":1"#));
    let answer = folder.read("log");
    let line = answer.lines().find(|line| line.contains(r#""told""#));
    let line = json::parse(line.unwrap()).unwrap();
    assert_eq!(text(&line, "type"), "board");
    let tasks = list(line.get("told").unwrap(), "tasks");
    assert_eq!(text(&tasks[0], "id"), id);
    until(&board, &id, |card| text(card, "state") != "running");
    board.stop();
}

#[test]
fn an_agent_reads_another_task_with_the_error_that_stopped_it() {
    let Bench {
        board,
        folder: _kept,
    } = bench("reads-other");
    let (mine, other) = (made(&board, &admin(), "one"), made(&board, &admin(), "two"));
    asks(&board, &mine, &admin());
    board
        .flow
        .fail(&other, "HTTP 400: Unsupported content type");
    let given = format!(r#"{{"id":"{other}"}}"#);
    let told = consult(&board, &mine, ("read", "get_task", &given)).unwrap();
    assert!(told.to_json().contains("Unsupported content type"));
    let acts = consult(
        &board,
        &mine,
        ("read", "create_task", r#"{"description":"x"}"#),
    );
    assert!(acts.unwrap_err().contains("was not allowed"));
    board.stop();
}

#[test]
fn an_agent_changes_other_tasks_but_never_its_own_nor_what_a_person_decides() {
    let Bench { folder, board } = bench("acts-other");
    let (mine, other) = (made(&board, &admin(), "one"), made(&board, &admin(), "two"));
    asks(&board, &mine, &admin());
    let told = consult(&board, &mine, ("act", "", "{}")).unwrap();
    let names = names(&told);
    assert!(names.contains(&"create_task") && names.contains(&"send_message"));
    for kept in ["merge_task", "decide_plan", "answer_agent", "delete_task"] {
        assert!(!names.contains(&kept), "{kept}");
        let given = format!(r#"{{"id":"{other}"}}"#);
        let refused = consult(&board, &mine, ("act", kept, &given));
        assert!(refused.unwrap_err().contains("ask the person"), "{kept}");
    }
    let rename = |id: &str| {
        let given = format!(r#"{{"id":"{id}","title":"new"}}"#);
        consult(&board, &mine, ("act", "update_task", &given))
    };
    assert!(rename(&mine).unwrap_err().contains("working on"));
    assert_eq!(text(&rename(&other).unwrap(), "title"), "new");
    let acts = folder.read("acts");
    assert!(acts.contains(&format!("client=task {mine}")), "{acts}");
    board.stop();
}

#[test]
fn an_agent_sees_no_more_than_who_asked_and_nothing_when_nobody_did() {
    let Bench {
        board,
        folder: _kept,
    } = bench("sees-as");
    let (mine, other) = (made(&board, &admin(), "one"), made(&board, &admin(), "two"));
    let given = format!(r#"{{"id":"{other}"}}"#);
    let guest = person("sso:guest", Role::Operator, true);
    asks(&board, &mine, &guest);
    let told = consult(&board, &mine, ("read", "get_task", &given));
    assert_eq!(told.unwrap_err(), "no such task");
    for gone in [Person::server(), person("left", Role::Admin, false)] {
        asks(&board, &mine, &gone);
        let told = consult(&board, &mine, ("read", "get_task", &given));
        assert!(told.unwrap_err().contains("nobody"), "{}", gone.id);
    }
    asks(&board, &mine, &person("bia", Role::Admin, false));
    let acts = consult(&board, &mine, ("act", "update_task", &given));
    assert!(acts.unwrap_err().contains("was not allowed"));
    board.stop();
}

#[test]
fn every_tool_that_only_sees_only_reads() {
    let mut seen = catalog::tools().filter(|(_, tool)| tool.group == Group::See);
    assert!(seen.all(|(_, tool)| tool.effect == Effect::Reads));
}

#[test]
fn the_engineer_s_own_task_reads_the_task_it_came_from_and_nothing_else() {
    let Bench {
        board,
        folder: _kept,
    } = bench("reads-source");
    let (from, other) = (made(&board, &admin(), "one"), made(&board, &admin(), "two"));
    let at = crate::machine::now();
    let missed = format!(
        r#"{{"id":"m1","kind":"tool","name":"Edit","status":"failed","ok":false,"at":{at},"output":"not found"}}"#
    );
    board
        .flow
        .store
        .change(&from, |card| card.push(json::parse(&missed).unwrap()));
    board.supervises();
    let own = board.flow.store.look(|cards| {
        let own = cards.iter().find(|card| crate::supervising::owns(card));
        own.map(|card| card.id().to_string())
    });
    let own = own.unwrap();
    let ask = |kind: &str, tool: &str, id: &str| {
        consult(&board, &own, (kind, tool, &format!(r#"{{"id":"{id}"}}"#)))
    };
    let told = ask("read", "get_task", &from).unwrap();
    assert!(told.to_json().contains("not found"));
    for (kind, tool, id) in [
        ("read", "get_task", &other),
        ("read", "get_diff", &from),
        ("act", "update_task", &from),
        ("act", "get_task", &from),
    ] {
        assert!(
            ask(kind, tool, id).unwrap_err().contains("nobody"),
            "{tool}"
        );
    }
    super::waited(|| {
        let card = board.flow.store.get(&own).unwrap();
        card.is("state", "waiting")
    });
    asks(&board, &own, &person("left", Role::Admin, false));
    let gone = ask("read", "get_task", &from);
    assert!(gone.unwrap_err().contains("nobody"));
    board.stop();
}
