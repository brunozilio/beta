use super::{Bench, admin, bench, person};
use crate::people::Person;
use crate::value::{list, object, string, text};
use crate::{Board, Group, Scope};
use access::Role;
use json::Value;

const GROUPS: [Group; 5] = [
    Group::See,
    Group::Work,
    Group::Approve,
    Group::Accounts,
    Group::Manage,
];

fn scope(groups: &[Group], squad: Option<&str>) -> Scope {
    Scope {
        groups: groups.to_vec(),
        squad: squad.map(str::to_string),
        address: "https://a.test".to_string(),
        client: "Claude".to_string(),
    }
}

fn names(board: &Board, who: &Person, scope: &Scope) -> Vec<String> {
    let found = board.used(who, scope, ("find_actions", &object(Vec::new())));
    let found = found.unwrap_or(Value::Null);
    let tools = board.tools(who, scope);
    let all = tools.iter().chain(list(&found, "actions"));
    all.map(|tool| text(tool, "name").to_string()).collect()
}

fn used(board: &Board, scope: &Scope, (name, given): (&str, &str)) -> Result<Value, String> {
    board.used(&admin(), scope, (name, &json::parse(given).unwrap()))
}

fn squad(folder: &crate::testing::Scratch, board: &Board, name: &str) -> String {
    folder.write(&format!("{name}/kept"), "");
    let path = folder.0.join(name).to_string_lossy().into_owned();
    let given = object(vec![
        ("name", string(name)),
        ("folders", Value::Array(vec![string(path)])),
    ]);
    let made = board.used(&admin(), &scope(&GROUPS, None), ("create_squad", &given));
    text(&made.unwrap(), "id").to_string()
}

#[test]
fn an_app_gets_only_what_was_granted_and_what_the_person_s_role_allows() {
    let Bench {
        board,
        folder: _kept,
    } = bench("granted");
    let all = names(&board, &admin(), &scope(&GROUPS, None));
    assert!(all.contains(&"merge_task".to_string()) && all.contains(&"list_people".to_string()));
    let seen = names(&board, &admin(), &scope(&[Group::See], None));
    assert!(seen.contains(&"list_tasks".to_string()) && !seen.contains(&"create_task".to_string()));
    let viewer = person("bia", Role::Viewer, false);
    let little = names(&board, &viewer, &scope(&GROUPS, None));
    assert!(!little.contains(&"create_task".to_string()));
    let given = Value::Object(vec![("description".to_string(), string("x"))]);
    let refused = board.used(&viewer, &scope(&GROUPS, None), ("create_task", &given));
    assert!(refused.unwrap_err().contains("was not allowed"));
    let refused = used(
        &board,
        &scope(&[Group::See], None),
        ("create_task", r#"{"description":"x","model":"a:one"}"#),
    );
    assert!(refused.unwrap_err().contains("was not allowed"));
    board.stop();
}

#[test]
fn an_app_kept_to_a_squad_reaches_no_task_of_another() {
    let Bench { folder, board } = bench("kept");
    let (one, two) = (squad(&folder, &board, "one"), squad(&folder, &board, "two"));
    let (whole, kept) = (scope(&GROUPS, None), scope(&GROUPS, Some(&one)));
    let make = |scope: &Scope, squad: &str| {
        let given =
            format!(r#"{{"description":"look at it","model":"a:one","project":"{squad}"}}"#);
        used(&board, scope, ("create_task", &given)).unwrap()
    };
    let other = make(&whole, &two);
    let mine = make(&kept, &two);
    assert_eq!(text(&mine, "project"), one);
    let id = |task: &Value| format!(r#"{{"id":"{}"}}"#, text(task, "id"));
    for name in ["get_task", "wait_for_task", "delete_task", "get_diff"] {
        let refused = used(&board, &kept, (name, &id(&other)));
        assert_eq!(refused, Err("no such task".to_string()), "{name}");
    }
    assert!(used(&board, &kept, ("get_task", &id(&mine))).is_ok());
    let listed = used(&board, &kept, ("list_tasks", "{}")).unwrap();
    assert_eq!(list(&listed, "tasks").len(), 1);
    assert!(!names(&board, &admin(), &kept).contains(&"list_people".to_string()));
    assert!(used(&board, &kept, ("read_activity", "{}")).is_err());
    board.stop();
}

#[test]
fn what_an_app_does_is_noted_with_its_name() {
    let Bench { folder, board } = bench("noted by app");
    used(
        &board,
        &scope(&GROUPS, None),
        ("create_task", r#"{"description":"x","model":"a:one"}"#),
    )
    .unwrap();
    let acts = folder.read("acts");
    assert!(
        acts.contains("ana task create") && acts.contains("via=mcp client=Claude"),
        "{acts}"
    );
    board.stop();
}

#[test]
fn what_is_used_less_is_found_by_its_words_and_run_by_what_it_does() {
    let Bench {
        board,
        folder: _kept,
    } = bench("found");
    let whole = scope(&GROUPS, None);
    let few = board.tools(&admin(), &whole);
    assert!(few.len() < 30, "{}", few.len());
    let found = used(
        &board,
        &whole,
        ("find_actions", r#"{"words":"who has access people"}"#),
    );
    let found = found.unwrap();
    assert_eq!(text(&list(&found, "actions")[0], "name"), "list_people");
    assert!(used(&board, &whole, ("read_action", r#"{"name":"list_people"}"#)).is_ok());
    let wrong = used(&board, &whole, ("run_action", r#"{"name":"list_people"}"#));
    assert_eq!(wrong, Err("use read_action for list_people".to_string()));
    let wrong = used(
        &board,
        &whole,
        ("read_action", r#"{"name":"delete_squad"}"#),
    );
    assert_eq!(wrong, Err("use run_action for delete_squad".to_string()));
    let little = scope(&[Group::See], None);
    let refused = used(
        &board,
        &little,
        (
            "run_action",
            r#"{"name":"delete_squad","arguments":{"id":"x"}}"#,
        ),
    );
    assert!(refused.unwrap_err().contains("was not allowed"));
    board.stop();
}

#[test]
fn a_task_an_app_creates_is_worked_on_in_the_person_s_language() {
    let Bench {
        board,
        folder: _kept,
    } = bench("app tongue");
    let whole = scope(&GROUPS, None);
    let make = || {
        let made = used(
            &board,
            &whole,
            ("create_task", r#"{"description":"x","model":"a:one"}"#),
        )
        .unwrap();
        let card = board.flow.store.get(text(&made, "id")).unwrap();
        card.text("language").to_string()
    };
    assert_eq!(make(), "");
    board.people.speak("ana", "pt").unwrap();
    assert_eq!(make(), "pt");
    board.stop();
}

#[test]
fn an_administrator_reads_what_the_agents_did_with_the_usage_when_they_ask_for_it() {
    let Bench {
        board,
        folder: _kept,
    } = bench("work");
    let read = |given: &str| {
        let asked = format!(r#"{{"name":"get_usage","arguments":{given}}}"#);
        used(&board, &scope(&GROUPS, None), ("read_action", &asked)).unwrap()
    };
    let told = read(r#"{"work":"1"}"#);
    let total = told.get("work").and_then(|work| work.get("total"));
    assert_eq!(total.unwrap().get("calls"), Some(&Value::Number(0.0)));
    assert!(read("{}").get("work").is_none());
}
