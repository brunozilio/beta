use super::{ANSWER, hook};
use crate::hooks::reminders::testing::{Bed, fired};
use json::Value;
use sdk::Attempt;
use sdk::hook::Event;

fn config(text: &str) -> Value {
    json::parse(text).unwrap()
}

#[test]
fn once_the_time_since_the_first_call_is_over_every_tool_is_refused_with_word_to_answer() {
    let bed = Bed::default();
    let hooks = [hook(&config(r#"{"answer_after":600}"#)).unwrap()];
    let args = config("{}");
    let attempt = Attempt {
        tool: "Read",
        args: &args,
        read_only: true,
        edits: false,
        paths: &[],
        root: "/work",
        files: &bed.disk,
        skill: None,
    };
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let at = |ms| {
        bed.bench.at(ms);
        fired(&hooks, &bed.ctx(), &event, false).block
    };
    assert_eq!(at(5_000), None);
    assert_eq!(at(604_999), None);
    assert_eq!(at(605_000).as_deref(), Some(ANSWER));
    assert_eq!(at(700_000).as_deref(), Some(ANSWER));
}

#[test]
fn a_run_told_no_time_has_no_such_limit() {
    for text in ["{}", r#"{"answer_after":0}"#, r#"{"answer_after":"soon"}"#] {
        assert!(hook(&config(text)).is_none(), "{text}");
    }
}
