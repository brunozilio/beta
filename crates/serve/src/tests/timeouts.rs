use super::{Channel, echo, open, parsed, status_of};
use crate::steps::GRACE;
use json::Value;
use sdk::{Policy, Retry};
use testkit::workflow;

#[test]
fn a_step_that_never_answers_after_step_cancel_is_given_up_and_the_run_goes_on() {
    let channel = open();
    let policy = Policy {
        retry: Retry::default(),
        start_to_close: Some(100),
        ..Policy::default()
    };
    let slow = workflow("slow").step("wait").policy(policy).build();
    channel.ready("", vec![slow]);
    channel.request("run.start", parsed(r#"{"workflow":"slow","run":"w-1"}"#));
    let mut cancelled = Vec::new();
    let said = loop {
        let message = channel.read();
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            break Channel::answer_of(&message);
        };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        match (method, message.get("id")) {
            ("step.run", Some(_)) => channel.clock.advance(200),
            ("step.cancel", None) => {
                cancelled.push(params);
                channel.clock.advance(GRACE + 1);
            }
            (_, Some(asked)) => channel.reply(asked, channel.steps(method, &params, &echo)),
            (_, None) => {}
        }
    };
    assert_eq!(status_of(&said), "failed", "{said:?}");
    assert!(format!("{said:?}").contains("timeout"), "{said:?}");
    assert_eq!(cancelled.len(), 1);
    let node = cancelled[0].get("node").and_then(Value::as_str);
    assert_eq!(node, Some("wait"));
    assert!(cancelled[0].get("key").and_then(Value::as_str).is_some());
}
