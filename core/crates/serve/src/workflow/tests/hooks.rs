use super::{echo, fault, open, parsed, status_of};
use json::Value;
use sdk::workflow::Event;
use std::sync::Mutex;
use testkit::workflow::workflow;

const LISTENS: &str = r#","listens":[{"event":"PostStep","steps":["charge"]},{"event":"PreStep","steps":["ship"]},"RunEnd"]"#;

#[test]
fn hooks_the_channel_listens_to_mask_an_output_block_a_step_and_see_the_end() {
    let channel = open();
    channel.ready(
        LISTENS,
        vec![workflow("order").chain(&["charge", "ship"]).build()],
    );
    let heard = Mutex::new(Vec::new());
    let serve = |method: &str, params: &Value| {
        if method != "hook.run" {
            return channel.steps(method, params, &|_| Ok(parsed(r#"{"card":"4242"}"#)));
        }
        let event = params.get("event").unwrap();
        let name = event
            .get("type")
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        let context = params.get("context").unwrap();
        let node = context.get("node").and_then(Value::as_str).unwrap_or("-");
        heard.lock().unwrap().push(format!("{name} {node}"));
        Ok(match name.as_str() {
            "PostStep" => parsed(r#"{"update":{"output":{"card":"****"}},"notes":["masked"]}"#),
            "PreStep" => parsed(r#"{"block":"not today"}"#),
            _ => Value::Null,
        })
    };
    let said = channel.call(
        "run.start",
        parsed(r#"{"workflow":"order","run":"h-1"}"#),
        &serve,
    );
    assert_eq!(status_of(&said), "failed", "{said:?}");
    let failure = said
        .unwrap()
        .get("outcome")
        .and_then(|outcome| outcome.get("failure"))
        .cloned();
    let message = failure.as_ref().and_then(|failure| failure.get("message"));
    assert_eq!(
        message.and_then(Value::as_str),
        Some("step ship failed: not today")
    );
    assert_eq!(
        heard.into_inner().unwrap(),
        ["PostStep charge", "PreStep ship", "RunEnd -"]
    );
    let masked = channel
        .journal
        .events("h-1")
        .into_iter()
        .find_map(|event| match event {
            Event::StepCompleted { output, .. } => Some(output),
            _ => None,
        });
    assert_eq!(masked, Some(parsed(r#"{"card":"****"}"#)));
    let notes = channel.told("run.note");
    let note = notes
        .iter()
        .find_map(|note| note.get("note").and_then(Value::as_str));
    assert_eq!(note, Some("masked"));
}

#[test]
fn a_hook_that_answers_in_a_shape_the_engine_does_not_read_blocks_the_step() {
    let channel = open();
    channel.ready(
        r#","listens":["PreStep"]"#,
        vec![workflow("one").step("only").build()],
    );
    let serve = |method: &str, params: &Value| match method {
        "hook.run" => Ok(parsed(r#"{"block":"x","surprise":true}"#)),
        _ => channel.steps(method, params, &echo),
    };
    let said = channel.call(
        "run.start",
        parsed(r#"{"workflow":"one","run":"h-2"}"#),
        &serve,
    );
    assert_eq!(status_of(&said), "failed", "{said:?}");
    assert!(format!("{said:?}").contains("surprise"), "{said:?}");
}

#[test]
fn a_hook_that_fails_in_the_channel_is_a_note_after_the_step() {
    let channel = open();
    channel.ready(
        r#","listens":["PostStep"]"#,
        vec![workflow("one").step("only").build()],
    );
    let serve = |method: &str, params: &Value| match method {
        "hook.run" => Err(fault("the hook threw")),
        _ => channel.steps(method, params, &echo),
    };
    let said = channel.call(
        "run.start",
        parsed(r#"{"workflow":"one","run":"h-3"}"#),
        &serve,
    );
    assert_eq!(status_of(&said), "completed", "{said:?}");
    let notes = channel.told("run.note");
    assert!(format!("{notes:?}").contains("the hook threw"), "{notes:?}");
}
