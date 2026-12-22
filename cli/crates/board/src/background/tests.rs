use super::{read, reads};
use crate::testing::parsed;
use json::Value;

const ITEMS: &str = r#"[
{"kind":"tool","name":"Bash","status":"done","input":{"command":"old"},"output":"Started bg_1 in the background. Read it."},
{"kind":"tool","name":"Bash","status":"done","input":{"command":"cargo test"},"output":"Started bg_1 in the background. Read it."},
{"kind":"tool","name":"Bash","status":"done","input":{"command":"other"},"output":"Started bg_10 in the background. Read it."},
{"kind":"tool","name":"TaskOutput","status":"done","input":{"task_id":"bg_1"},"output":"running\nCompiling"},
{"kind":"tool","name":"TaskOutput","status":"done","input":{"task_id":"bg_10"},"output":"running\nelse"},
{"kind":"tool","name":"TaskOutput","status":"done","input":{"shell_id":"bg_1"},"output":"running\n(no new output)"},
{"kind":"tool","name":"TaskOutput","status":"done","input":{"task_id":"bg_1"},"output":"exited with status 0\ntest result: ok. 3 passed; 0 failed"}]"#;

fn items() -> Vec<Value> {
    match parsed(ITEMS) {
        Value::Array(items) => items,
        _ => Vec::new(),
    }
}

#[test]
fn a_background_command_is_read_whole_across_its_polls_once_it_ends() {
    let items = items();
    let (command, output, ok) = read(&items).unwrap();
    assert_eq!(command, "cargo test");
    let whole = "Compiling\ntest result: ok. 3 passed; 0 failed";
    assert_eq!(output, whole);
    assert!(ok);
    assert!(read(&items[..6]).is_none());
    assert!(read(&items[3..]).is_none());
    assert!(reads(&items[0]).is_none());
}
