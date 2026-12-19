use super::{Channel, echo, open, parsed, status_of};
use json::Value;
use sdk::workflow::{Event, Failure, StepCall};
use testkit::workflow::workflow;

fn approval() -> sdk::workflow::Definition {
    workflow("approval")
        .signal("wait", "go", None)
        .next("ok")
        .step("ok")
        .build()
}

fn order() -> sdk::workflow::Definition {
    workflow("order")
        .sub("kid", "approval", 1)
        .next("ship")
        .step("ship")
        .build()
}

fn parked(channel: &Channel, workflow: &str) {
    let said = channel.start(
        &format!(r#"{{"workflow":"{workflow}","run":"o-1","input":null}}"#),
        &echo,
    );
    assert_eq!(status_of(&said), "parked", "{said:?}");
}

fn ended(channel: &Channel, run: &str) -> Option<&'static str> {
    let events = channel.journal.events(run);
    events.last().filter(|event| event.ends()).map(Event::name)
}

fn carried(channel: &Channel) -> Vec<(String, String)> {
    let told = channel.told("run.carried");
    let pair = |params: &Value| {
        let run = params
            .get("run")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let outcome = params
            .get("outcome")
            .and_then(|outcome| outcome.get("status"));
        let status = outcome.and_then(Value::as_str).unwrap_or_default();
        (run.to_string(), status.to_string())
    };
    told.iter().map(pair).collect()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |(run, status): &(&str, &str)| (run.to_string(), status.to_string());
    expected.iter().map(owned).collect()
}

#[test]
fn a_parked_child_signalled_by_its_own_id_completes_its_parent_in_the_same_call() {
    let channel = open();
    channel.ready("", vec![approval(), order()]);
    parked(&channel, "order");
    let said = channel.run_call(
        "run.signal",
        r#"{"run":"o-1/kid.1","name":"go","payload":null}"#,
        &echo,
    );
    assert_eq!(status_of(&said), "completed", "{said:?}");
    let answered = said.unwrap();
    assert_eq!(
        answered.get("run").and_then(Value::as_str),
        Some("o-1/kid.1")
    );
    assert_eq!(
        answered.get("outcome"),
        Some(&parsed(r#"{"status":"completed","output":{"node":"ok"}}"#))
    );
    assert_eq!(ended(&channel, "o-1"), Some("WorkflowCompleted"));
    assert_eq!(carried(&channel), pairs(&[("o-1", "completed")]));
}

#[test]
fn a_child_that_fails_after_its_signal_fails_its_parent_in_the_same_call() {
    let channel = open();
    channel.ready("", vec![approval(), order()]);
    parked(&channel, "order");
    let step = |call: &StepCall| match call.node.as_str() {
        "ok" => Err(Failure::fatal("out of stock")),
        _ => echo(call),
    };
    let said = channel.run_call(
        "run.signal",
        r#"{"run":"o-1/kid.1","name":"go","payload":null}"#,
        &step,
    );
    assert_eq!(status_of(&said), "failed", "{said:?}");
    assert_eq!(ended(&channel, "o-1/kid.1"), Some("WorkflowFailed"));
    assert_eq!(ended(&channel, "o-1"), Some("WorkflowFailed"));
    assert_eq!(carried(&channel), pairs(&[("o-1", "failed")]));
}

#[test]
fn a_grandchild_signalled_by_its_own_id_completes_every_run_above_it() {
    let channel = open();
    let middle = workflow("middle")
        .sub("low", "approval", 1)
        .next("done")
        .step("done")
        .build();
    let top = workflow("top").sub("mid", "middle", 1).build();
    channel.ready("", vec![approval(), middle, top]);
    parked(&channel, "top");
    let said = channel.run_call(
        "run.signal",
        r#"{"run":"o-1/mid.1/low.1","name":"go","payload":null}"#,
        &echo,
    );
    assert_eq!(status_of(&said), "completed", "{said:?}");
    assert_eq!(ended(&channel, "o-1/mid.1"), Some("WorkflowCompleted"));
    assert_eq!(ended(&channel, "o-1"), Some("WorkflowCompleted"));
    let expected = [("o-1/mid.1", "completed"), ("o-1", "completed")];
    assert_eq!(carried(&channel), pairs(&expected));
}

#[test]
fn a_child_cancelled_by_its_own_id_ends_its_parent_in_the_same_call() {
    let channel = open();
    channel.ready("", vec![approval(), order()]);
    parked(&channel, "order");
    let said = channel.run_call("run.cancel", r#"{"run":"o-1/kid.1"}"#, &echo);
    assert_eq!(status_of(&said), "cancelled", "{said:?}");
    assert_eq!(ended(&channel, "o-1"), Some("WorkflowFailed"));
    assert_eq!(carried(&channel), pairs(&[("o-1", "failed")]));
}
