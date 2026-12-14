use super::{json, result};
use sdk::hook::{Update, Work};

fn read(event: &str, text: &str) -> sdk::HookResult {
    result(event, &::json::parse(text).unwrap()).unwrap()
}

#[test]
fn every_field_of_a_hook_answer_is_read() {
    let answer = read(
        "PreToolUse",
        "{\"context\":\"c\",\"show\":\"s\",\"confirm\":\"sure?\",\"allow\":true,\"update\":{\"args\":{\"a\":1}},\"run\":[{\"kind\":\"message\",\"text\":\"go\"}]}",
    );
    assert_eq!(answer.context.as_deref(), Some("c"));
    assert_eq!(answer.show.as_deref(), Some("s"));
    assert_eq!(answer.confirm.as_deref(), Some("sure?"));
    assert!(answer.allow);
    assert_eq!(answer.run, vec![Work::Message("go".into())]);
    assert!(matches!(answer.update, Some(Update::Args(_))));
}

#[test]
fn an_update_is_read_as_the_event_it_answers() {
    let prompt = read(
        "UserPromptSubmit",
        "{\"update\":{\"prompt\":{\"text\":\"new\"}}}",
    );
    assert_eq!(prompt.update, Some(Update::Prompt("new".into())));
    let root = read("SubagentStart", "{\"update\":{\"root\":\"/tree\"}}");
    assert_eq!(root.update, Some(Update::Root("/tree".into())));
    let shown = read("ModelStream", "{\"update\":{\"shown\":\"***\"}}");
    assert_eq!(shown.update, Some(Update::Shown("***".into())));
}

#[test]
fn an_answer_written_back_reads_the_same() {
    let answer = read(
        "SystemPrompt",
        "{\"block\":\"no\",\"messages\":{\"from\":0,\"with\":[]},\"update\":{\"system\":\"S\"}}",
    );
    assert_eq!(read("SystemPrompt", &json(&answer).to_json()), answer);
}

#[test]
fn a_work_item_of_no_known_kind_is_refused_with_the_kinds() {
    let refused = result(
        "Stop",
        &::json::parse("{\"run\":[{\"kind\":\"dance\"}]}").unwrap(),
    );
    assert!(
        refused
            .unwrap_err()
            .contains("a message, a tool or an agent")
    );
}
