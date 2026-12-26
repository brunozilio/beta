use super::{ask, changes, decide, forget, given, shown, wanted};
use crate::owners::Owner;
use crate::people::Person;
use crate::testing::{Scratch, parsed};
use crate::value::{list, text};
use access::Role;
use json::Value;
use std::path::Path;

const CATALOG: &str =
    r#"[{"name":"notion","label":"Notion","servers":["https://mcp.notion.test/mcp"]}]"#;

fn person(id: &str, role: Role) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_string(),
        role,
        alone: false,
    }
}

fn asks(data: &Path, id: &str, tool: &str, url: &str, now: u64) {
    let catalog = parsed(CATALOG);
    let wanted = wanted(catalog.as_array().unwrap(), tool, url).unwrap();
    ask(data, &person(id, Role::Operator), wanted, now).unwrap();
}

fn seen(data: &Path, id: &str, role: Role) -> Vec<Value> {
    let decides = role >= Role::Admin;
    let all = shown(data, &person(id, role), decides, |who| who != "gone").unwrap();
    all.as_array().unwrap().to_vec()
}

#[test]
fn a_tool_of_the_catalog_brings_its_own_addresses_and_another_needs_a_safe_one() {
    let catalog = parsed(CATALOG);
    let catalog = catalog.as_array().unwrap();
    let known = wanted(catalog, "notion", "https://evil.test").unwrap();
    assert_eq!((known.label.as_str(), known.url.as_str()), ("Notion", ""));
    assert_eq!(known.servers.len(), 1);
    let own = wanted(catalog, "docs", "https://docs.test/mcp").unwrap();
    assert_eq!(own.label, "docs.test/mcp");
    for (tool, url) in [
        ("docs", ""),
        ("docs", "http://docs.test"),
        ("docs", "https://notion.so@evil.test"),
        ("docs", "https://docs.test/a b"),
        ("../docs", "https://docs.test"),
        ("", "https://docs.test"),
    ] {
        assert!(wanted(catalog, tool, url).is_err(), "{tool} {url}");
    }
}

#[test]
fn only_an_answered_request_gives_a_tool_and_only_to_whoever_asked() {
    let folder = Scratch::new("granting");
    let data = folder.0.as_path();
    asks(data, "ana", "notion", "", 1);
    asks(data, "gone", "notion", "", 2);
    let waiting = seen(data, "root", Role::Admin);
    assert_eq!(waiting.len(), 1);
    assert!(seen(data, "bia", Role::Operator).is_empty());
    assert_eq!(given(data, "ana").unwrap(), Value::Array(Vec::new()));
    let id = text(&waiting[0], "id").to_string();
    let done = decide(data, (&id, "root"), (true, false)).unwrap();
    assert_eq!(done.as_deref(), Some("ana"));
    assert_eq!(decide(data, (&id, "root"), (true, true)), Ok(None));
    let granted = given(data, "ana").unwrap();
    let granted = &granted.as_array().unwrap()[0];
    assert_eq!(text(granted, "name"), "notion");
    assert_eq!(list(granted, "servers").len(), 1);
    assert_eq!(granted.get("changes"), Some(&Value::Bool(false)));
    let owner = |role: Role| Owner::with("ana", role);
    assert_eq!(changes(data, &owner(Role::Operator), "notion"), Ok(false));
    assert_eq!(changes(data, &owner(Role::Operator), "jira"), Ok(true));
    assert_eq!(changes(data, &owner(Role::Admin), "notion"), Ok(true));
    forget(data, "ana").unwrap();
    assert_eq!(given(data, "ana").unwrap(), Value::Array(Vec::new()));
}

#[test]
fn asking_again_changes_what_waits_and_a_refusal_keeps_what_was_approved() {
    let folder = Scratch::new("granting-again");
    let data = folder.0.as_path();
    asks(data, "ana", "docs", "https://docs.test/mcp", 1);
    let first = text(&seen(data, "root", Role::Admin)[0], "id").to_string();
    asks(data, "ana", "docs", "https://other.test/mcp", 2);
    assert_eq!(decide(data, (&first, "root"), (true, true)), Ok(None));
    let id = |data: &Path| text(&seen(data, "root", Role::Admin)[0], "id").to_string();
    decide(data, (&id(data), "root"), (true, true)).unwrap();
    asks(data, "ana", "docs", "https://third.test/mcp", 3);
    decide(data, (&id(data), "root"), (false, true)).unwrap();
    let kept = given(data, "ana").unwrap();
    let kept = kept.as_array().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(text(&kept[0], "url"), "https://other.test/mcp");
    let states = seen(data, "ana", Role::Operator);
    assert_eq!(states.len(), 2);
}

#[test]
fn a_file_that_cannot_be_read_gives_nothing() {
    let folder = Scratch::new("granting-broken");
    folder.write("tools.json", "{");
    assert!(given(&folder.0, "ana").is_err());
    let owner = Owner::with("ana", Role::Operator);
    assert!(changes(&folder.0, &owner, "jira").is_err());
}

#[test]
fn refusals_never_use_up_what_a_person_may_ask_and_two_people_never_share_an_item() {
    let folder = Scratch::new("granting-many");
    let data = folder.0.as_path();
    let docs = |at: u64| format!("docs{at}");
    for at in 0..45 {
        asks(data, "ana", &docs(at), "https://docs.test/mcp", at);
        let id = format!("ana:{}:{at}", docs(at));
        decide(data, (&id, "root"), (false, false)).unwrap();
    }
    assert!(seen(data, "ana", Role::Operator).len() <= 40);
    for at in 60..101 {
        asks(data, "ana", &docs(at), "https://docs.test/mcp", at);
        let id = format!("ana:{}:{at}", docs(at));
        decide(data, (&id, "root"), (true, false)).unwrap();
    }
    asks(data, "ana", &docs(60), "https://docs.test/mcp", 101);
    decide(data, ("ana:docs60:101", "root"), (true, true)).unwrap();
    asks(data, "ana", "notion", "", 50);
    asks(data, "bia", "notion", "", 50);
    let waiting = seen(data, "root", Role::Admin);
    assert_eq!(waiting.len(), 2);
    assert_ne!(text(&waiting[0], "key"), text(&waiting[1], "key"));
}

#[test]
fn what_is_approved_for_one_person_stays_small_enough_to_hand_to_a_program() {
    let folder = Scratch::new("granting-full");
    let data = folder.0.as_path();
    let url = format!("https://docs.test/{}", "a".repeat(280));
    for at in 0..200 {
        asks(data, "ana", &format!("docs{at}"), &url, at);
        decide(data, (&format!("ana:docs{at}:{at}"), "root"), (true, false)).unwrap();
    }
    assert!(given(data, "ana").unwrap().to_json().len() < 100_000);
    let another = wanted(&[], "more", &url).unwrap();
    assert!(ask(data, &person("ana", Role::Operator), another, 300).is_err());
    asks(data, "ana", "docs7", &url, 301);
}
