use super::JsonFiles;
use crate::store::Store;
use sdk::ports::Files;
use testkit::{Memory, said};

fn store(files: &Memory) -> JsonFiles<'_> {
    JsonFiles {
        files,
        home: "/home".to_string(),
    }
}

#[test]
fn a_conversation_saved_with_old_tool_names_comes_back_with_the_new_ones() {
    let files = Memory::default();
    let line = r#"{"role":"assistant","blocks":[{"type":"tool_use","id":"t1","name":"read_file","input":{"path":"a.rs"}}]}"#;
    files.write("/home/sessions/0002-b.jsonl", line).unwrap();
    let loaded = store(&files).load("0002-b").unwrap();
    let named = match &loaded[0].blocks[0] {
        sdk::Block::ToolUse { name, .. } => name.clone(),
        other => format!("{other:?}"),
    };
    assert_eq!(named, "Read");
}

#[test]
fn conversations_are_lines_of_json_under_sessions_and_come_back_in_order() {
    let files = Memory::default();
    let store = store(&files);
    store.append("0001-a", &[said("first")]).unwrap();
    store.append("0001-a", &[said("second")]).unwrap();
    assert_eq!(store.load("0001-a").unwrap().len(), 2);
    assert_eq!(
        files
            .read("/home/sessions/0001-a.jsonl")
            .unwrap()
            .lines()
            .count(),
        2
    );
    store.name("0001-a", "Kiro sign-in").unwrap();
    assert_eq!(store.title("0001-a").as_deref(), Some("Kiro sign-in"));
    assert_eq!(store.conversations(), vec!["0001-a".to_string()]);
    store.rewrite("0001-a", &[]).unwrap();
    assert!(store.conversations().is_empty());
}

#[test]
fn the_usage_of_each_call_is_a_line_of_json_beside_its_conversation() {
    let files = Memory::default();
    let store = store(&files);
    assert!(store.spending("0001-a").is_empty());
    let call = json::parse(r#"{"part":"main","input":12}"#).unwrap();
    store.spend("0001-a", &call).unwrap();
    store.spend("0001-a", &call).unwrap();
    files
        .append("/home/sessions/0001-a.usage", "{cut\n")
        .unwrap();
    assert_eq!(store.spending("0001-a"), vec![call.clone(), call.clone()]);
    assert!(store.conversations().is_empty());
    assert!(store.spend("../x", &call).is_err());
}

#[test]
fn the_configuration_is_config_json_and_a_broken_one_says_which_file_to_fix() {
    let files = Memory::default();
    let store = store(&files);
    assert_eq!(store.config(), Ok(None));
    store
        .save_config(&json::parse(r#"{"model":"a:b"}"#).unwrap())
        .unwrap();
    assert!(files.read("/home/config.json").unwrap().contains("a:b"));
    files.write("/home/config.json", "{oops").unwrap();
    assert!(store.config().unwrap_err().contains("/home/config.json"));
}

#[test]
fn an_id_that_could_leave_the_folder_is_refused() {
    let files = Memory::default();
    let store = store(&files);
    assert!(store.load("../config").is_err());
    assert!(store.append("a/b", &[]).is_err());
    assert!(store.name("", "t").is_err());
}
