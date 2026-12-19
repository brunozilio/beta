use super::*;
use sdk::Role;

const ASKED: &str = r#"{"role":"user","blocks":[{"type":"text","text":"hi"}]}"#;
const CALLED: &str =
    r#"{"role":"assistant","blocks":[{"type":"tool_use","id":"t1","name":"Read","input":{}}]}"#;
const RESULT: &str = r#"{"role":"user","blocks":[{"type":"tool_result","id":"t1","content":"ok","is_error":false}]}"#;
const ANSWERED: &str = r#"{"role":"assistant","blocks":[{"type":"text","text":"done"}]}"#;

fn read(lines: &[&str]) -> Result<Kept, String> {
    kept(&lines.join("\n"), |message| message)
}

#[test]
fn the_lines_written_by_the_store_are_read_by_this_test() {
    let whole = read(&[ASKED, CALLED, RESULT, ANSWERED]).unwrap();
    assert_eq!(whole.messages.len(), 4);
    assert!(!whole.torn);
    assert_eq!(calls(&whole.messages[1]), vec!["t1"]);
    assert_eq!(results(&whole.messages[2]), vec!["t1"]);
}

#[test]
fn a_torn_final_line_is_dropped_and_the_rest_comes_back() {
    let kept = read(&[ASKED, ANSWERED, r#"{"role":"user","blo"#]).unwrap();
    assert!(kept.torn);
    assert_eq!(kept.messages.len(), 2);
    assert_eq!(kept.messages[1].role, Role::Assistant);
}

#[test]
fn a_tool_call_whose_result_was_torn_is_dropped_with_it() {
    let kept = read(&[
        ASKED,
        CALLED,
        r#"{"role":"user","blocks":[{"type":"tool_res"#,
    ])
    .unwrap();
    assert!(kept.torn);
    assert_eq!(kept.messages.len(), 1);
}

#[test]
fn a_tool_result_whose_call_is_missing_is_dropped_after_a_torn_line() {
    let kept = read(&[ASKED, ANSWERED, RESULT, "{"]).unwrap();
    assert_eq!(kept.messages.len(), 2);
    let kept = read(&[ASKED, CALLED, RESULT, "{"]).unwrap();
    assert_eq!(kept.messages.len(), 3);
}

#[test]
fn a_line_that_cannot_be_read_in_the_middle_is_an_error_naming_the_line() {
    let Err(error) = read(&[ASKED, "{", ANSWERED]) else {
        panic!("a broken middle line was accepted");
    };
    assert!(error.contains("line 2"), "{error}");
    assert!(error.contains("fix or delete"), "{error}");
}

#[test]
fn a_whole_conversation_that_ends_in_a_tool_call_is_left_as_it_is() {
    let kept = read(&[ASKED, CALLED]).unwrap();
    assert!(!kept.torn);
    assert_eq!(kept.messages.len(), 2);
}
