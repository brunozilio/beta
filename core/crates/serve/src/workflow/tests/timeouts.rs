use super::{Channel, echo, open, parsed, status_of, text_of};
use crate::workflow::hello::GRACE;
use json::Value;
use sdk::workflow::{Policy, Retry};
use testkit::workflow::workflow;

fn slow() -> sdk::workflow::Definition {
    let policy = Policy {
        retry: Retry::default(),
        start_to_close: Some(100),
        ..Policy::default()
    };
    workflow("slow").step("wait").policy(policy).build()
}

fn timed_out(channel: &Channel, grace: i64) -> (super::Said, Vec<Value>, Option<Value>) {
    channel.request("run.start", parsed(r#"{"workflow":"slow","run":"w-1"}"#));
    let mut cancelled = Vec::new();
    let mut asked = None;
    let said = loop {
        let message = channel.read();
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            break Channel::answer_of(&message);
        };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        match (method, message.get("id")) {
            ("step.run", Some(id)) => {
                asked = Some(id.clone());
                channel.clock.advance(200);
            }
            ("step.cancel", None) => {
                cancelled.push(params);
                channel.clock.advance(grace + 1);
            }
            (_, Some(asked)) => channel.reply(asked, channel.steps(method, &params, &echo)),
            (_, None) => {}
        }
    };
    (said, cancelled, asked)
}

#[test]
fn a_step_that_never_answers_after_step_cancel_is_given_up_and_the_run_goes_on() {
    let channel = open();
    channel.ready("", vec![slow()]);
    let (said, cancelled, _) = timed_out(&channel, GRACE as i64);
    assert_eq!(status_of(&said), "failed", "{said:?}");
    assert!(format!("{said:?}").contains("timeout"), "{said:?}");
    assert_eq!(cancelled.len(), 1);
    let node = cancelled[0].get("node").and_then(Value::as_str);
    assert_eq!(node, Some("wait"));
    assert!(cancelled[0].get("key").and_then(Value::as_str).is_some());
    let kind = cancelled[0]
        .get("failure")
        .and_then(|failure| failure.get("kind"));
    assert_eq!(kind.and_then(Value::as_str), Some("timeout"));
}

#[test]
fn a_step_answer_that_comes_after_the_grace_is_told_back_as_step_late() {
    let channel = open();
    channel.ready(r#","grace":500"#, vec![slow()]);
    let (said, cancelled, asked) = timed_out(&channel, 500);
    assert_eq!(status_of(&said), "failed", "{said:?}");
    channel.reply(&asked.unwrap(), Ok(parsed(r#"{"output":1}"#)));
    let late = loop {
        let message = channel.read();
        if message.get("method").and_then(Value::as_str) == Some("step.late") {
            break message.get("params").cloned().unwrap();
        }
    };
    let key = cancelled[0].get("key").cloned().unwrap();
    assert_eq!(late.get("key"), Some(&key));
    assert_eq!(late.get("node").and_then(Value::as_str), Some("wait"));
    assert_eq!(late.get("run").and_then(Value::as_str), Some("w-1"));
    assert_eq!(late.get("attempt"), Some(&Value::Number(1.0)));
}

#[test]
fn a_grace_past_ten_minutes_is_refused_with_the_bounds() {
    let channel = open();
    let refused = channel.hello(r#","grace":600001"#).unwrap_err();
    assert!(
        text_of(&refused).contains("from 0 to 600000"),
        "{refused:?}"
    );
    let negative = channel.hello(r#","grace":-1"#).unwrap_err();
    assert!(text_of(&negative).contains("grace"), "{negative:?}");
}
