use super::{Agents, MOST};
use crate::people::Person;
use crate::testing::{Scratch, parsed};
use crate::value::{list, text, whole};
use json::Value;
use std::path::Path;

const TASK: &str = "t";
const AT: (&str, &str) = (TASK, "explore-1");

fn begun(agents: &Agents, prompt: &str, carried: bool) {
    let event = format!(
        r#"{{"type":"agent_start","id":"explore-1","agent":"explore","label":"Look","prompt":"{prompt}"}}"#
    );
    agents.begun(TASK, &parsed(&event), carried);
}

fn heard(agents: &Agents, event: &str) {
    let event = event.replacen('{', r#"{"thread":"explore-1","#, 1);
    agents.heard(TASK, &parsed(&event), Path::new("/w"));
}

fn ended(agents: &Agents, ok: bool, words: &str) {
    let event = format!(r#"{{"type":"agent_done","id":"explore-1","ok":{ok},"text":"{words}"}}"#);
    agents.ended(TASK, &parsed(&event));
}

fn kinds(found: &Value) -> Vec<&str> {
    let items = list(found, "items").iter();
    items.map(|item| text(item, "kind")).collect()
}

fn run(agents: &Agents) {
    begun(agents, "Look around", false);
    heard(agents, r#"{"type":"thinking","text":"hm","last":true}"#);
    heard(
        agents,
        r#"{"type":"tool_use","id":"c1","name":"Read","input":{"file_path":"/w/a"}}"#,
    );
    heard(
        agents,
        r#"{"type":"tool_result","id":"c1","name":"Read","ok":true,"text":"x"}"#,
    );
    heard(agents, r#"{"type":"text","text":"Found it"}"#);
}

#[test]
fn an_agent_is_a_conversation_of_its_own_that_goes_on_when_it_is_written_to() {
    let agents = Agents::default();
    run(&agents);
    let found = agents.read(AT, 0).unwrap();
    assert_eq!(kinds(&found), ["user", "thought", "tool", "text"]);
    assert_eq!(
        (text(&found, "state"), text(&found, "label")),
        ("running", "Look")
    );
    ended(&agents, true, "Found it");
    let person = Person::server();
    agents.said(AT, &person, "and there?");
    begun(&agents, "and there?", true);
    let found = agents.read(AT, 3).unwrap();
    assert_eq!(kinds(&found), ["result", "user"]);
    assert_eq!(whole(&found, "from"), Some(3));
    ended(&agents, false, "it broke");
    let found = agents.read(AT, 5).unwrap();
    assert_eq!(
        (kinds(&found), text(&found, "state")),
        (vec!["error"], "failed")
    );
    assert!(agents.read((TASK, "other-1"), 0).is_none());
}

#[test]
fn an_agent_stopped_by_the_person_says_no_error_and_one_of_a_program_that_left_is_only_read() {
    let folder = Scratch::new("agents");
    let agents = Agents::default();
    agents.kept_in(folder.0.clone());
    run(&agents);
    assert!(agents.stop(AT));
    assert!(!agents.stop(AT));
    ended(&agents, false, "stopped");
    let found = agents.read(AT, 0).unwrap();
    assert_eq!(text(&found, "state"), "stopped");
    assert!(!kinds(&found).contains(&"error"));
    assert!(agents.here(AT));
    agents.lost(TASK);
    assert!(!agents.here(AT));
    let again = Agents::default();
    again.kept_in(folder.0.clone());
    assert_eq!(kinds(&again.read(AT, 0).unwrap()).len(), 4);
    assert!(!again.here(AT));
    begun(&again, "Another", false);
    assert_eq!(kinds(&again.read(AT, 0).unwrap()), ["user"]);
    assert!(again.here(AT));
    again.forget(TASK);
    assert!(again.read(AT, 0).is_none());
    assert!(!folder.0.join(TASK).exists());
}

#[test]
fn only_the_latest_items_are_kept_and_each_keeps_its_place() {
    let agents = Agents::default();
    begun(&agents, "Go", false);
    for at in 0..MOST {
        let name = format!(r#"{{"type":"tool_use","id":"c{at}","name":"Read","input":{{}}}}"#);
        heard(&agents, &name);
    }
    let found = agents.read(AT, 0).unwrap();
    assert_eq!(list(&found, "items").len(), MOST);
    assert_eq!(
        (whole(&found, "first"), whole(&found, "from")),
        (Some(1), Some(1))
    );
    let last = agents.read(AT, MOST as u64).unwrap();
    assert_eq!(list(&last, "items").len(), 1);
    let long = format!(
        r#"{{"type":"tool_use","id":"w","name":"Write","input":{{"content":"{}"}}}}"#,
        "x".repeat(90_000)
    );
    heard(&agents, &long);
    let last = agents.read(AT, MOST as u64 + 1).unwrap();
    let input = list(&last, "items")[0].get("input").unwrap();
    assert!(text(input, "content").len() < 21_000);
}

#[test]
fn a_name_that_could_leave_the_folder_is_never_written() {
    let folder = Scratch::new("agents-name");
    let agents = Agents::default();
    agents.kept_in(folder.0.join("agents"));
    let event = r#"{"type":"agent_start","id":"../../x-1","agent":"x","label":"x","prompt":"p"}"#;
    agents.begun(TASK, &parsed(event), false);
    assert!(agents.read((TASK, "../../x-1"), 0).is_some());
    assert!(!folder.0.join("agents").exists());
}
