use super::{Plan, Summarizer, summarized};
use json::Value;
use sdk::hook::Replace;
use sdk::{Block, Message, Role};
use std::cell::{Cell, RefCell};

fn plan(keep: u64) -> Plan<'static> {
    Plan {
        keep,
        budget: 0,
        focus: None,
        shared: false,
        cancelled: &|| false,
    }
}

fn shared(plan: Plan<'static>) -> Plan<'static> {
    Plan {
        shared: true,
        ..plan
    }
}

fn shrink(messages: &mut Vec<Message>, plan: &Plan, ask: &mut Summarizer) -> Result<bool, String> {
    let Some((cut, summary)) = summarized(messages, plan, ask)? else {
        return Ok(false);
    };
    let replace = Replace {
        from: 0,
        to: Some(cut),
        with: vec![Message {
            role: Role::User,
            blocks: vec![Block::Reminder(summary)],
        }],
    };
    replace.applied(messages)?;
    Ok(true)
}

fn user(text: &str) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::Text(text.to_string())],
    }
}

fn answer(text: &str) -> Message {
    Message {
        role: Role::Assistant,
        blocks: vec![Block::Text(text.to_string())],
    }
}

fn call(name: &str) -> Message {
    Message {
        role: Role::Assistant,
        blocks: vec![Block::ToolUse {
            id: format!("id-{name}"),
            name: name.to_string(),
            input: Value::Object(Vec::new()),
        }],
    }
}

fn result(name: &str, content: &str) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::ToolResult {
            id: format!("id-{name}"),
            content: content.to_string(),
            is_error: false,
            images: None,
        }],
    }
}

fn conversation() -> Vec<Message> {
    vec![
        user("one"),
        call("look"),
        result("look", "seen"),
        answer("two"),
        user("three"),
        answer("four"),
    ]
}

fn scripted(
    replies: Vec<Result<&'static str, &'static str>>,
    asked: &RefCell<Vec<(usize, String)>>,
) -> impl FnMut(&[Message], &str) -> Result<String, String> {
    let mut replies = replies.into_iter();
    move |history, text| {
        asked.borrow_mut().push((history.len(), text.to_string()));
        match replies.next() {
            Some(Ok(reply)) => Ok(reply.to_string()),
            Some(Err(refused)) => Err(refused.to_string()),
            None => Err("no reply left".to_string()),
        }
    }
}

#[test]
fn older_messages_become_one_summary_and_the_recent_ones_stay_verbatim() {
    let mut messages = vec![
        user(&"a".repeat(400)),
        answer(&"b".repeat(400)),
        user("second"),
        answer("done"),
    ];
    let asked = RefCell::new(Vec::new());
    let replies = vec![Ok(
        "<analysis>a</analysis><summary>Did the first part</summary>",
    )];
    assert_eq!(
        shrink(&mut messages, &plan(10), &mut scripted(replies, &asked)),
        Ok(true)
    );
    assert_eq!(messages.len(), 2);
    assert_eq!(
        messages[0].blocks,
        vec![Block::Reminder("Did the first part".to_string())]
    );
    assert_eq!(messages[1], answer("done"));
    let asked = asked.borrow();
    assert!(asked[0].1.starts_with("user: aaaa"));
    assert!(asked[0].1.contains("user: second"));
}

#[test]
fn a_tool_result_is_never_separated_from_its_call() {
    let mut messages = vec![user("look"), call("look"), result("look", &"x".repeat(800))];
    let asked = RefCell::new(Vec::new());
    let mut ask = scripted(vec![Ok("<summary>s</summary>")], &asked);
    shrink(&mut messages, &plan(10), &mut ask).unwrap();
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[1], call("look"));
}

#[test]
fn nothing_happens_when_there_is_nothing_older_to_summarize() {
    let mut messages = vec![user("hi")];
    let asked = RefCell::new(Vec::new());
    let compacted = shrink(&mut messages, &plan(0), &mut scripted(Vec::new(), &asked));
    assert_eq!(compacted, Ok(false));
    assert!(asked.borrow().is_empty());
}

#[test]
fn a_cut_off_summary_is_asked_again_once_with_the_reason() {
    let mut messages = vec![user("one"), answer("two"), user("three"), answer("four")];
    let asked = RefCell::new(Vec::new());
    let replies = vec![Ok("<summary>half"), Ok("<summary>whole</summary>")];
    shrink(&mut messages, &plan(0), &mut scripted(replies, &asked)).unwrap();
    assert_eq!(
        messages[0].blocks,
        vec![Block::Reminder("whole".to_string())]
    );
    assert!(
        asked.borrow()[1]
            .1
            .contains("rejected: the summary was cut off")
    );
}

#[test]
fn a_second_bad_summary_fails_and_leaves_the_conversation_alone() {
    let mut messages = conversation();
    let before = messages.clone();
    let asked = RefCell::new(Vec::new());
    let replies = vec![Ok("  "), Ok("  ")];
    let failed = shrink(&mut messages, &plan(0), &mut scripted(replies, &asked)).unwrap_err();
    assert!(failed.contains("try /compact again"), "{failed}");
    assert_eq!(messages, before);
}

#[test]
fn the_focus_and_the_budget_shape_the_request() {
    let mut messages = vec![
        user("start"),
        call("first"),
        result("first", &"x".repeat(1_500)),
        call("second"),
        result("second", "small"),
        answer("end"),
    ];
    let asked = RefCell::new(Vec::new());
    let plan = Plan {
        budget: 300,
        focus: Some("keep the file names"),
        ..plan(0)
    };
    let mut ask = scripted(vec![Ok("<summary>s</summary>")], &asked);
    shrink(&mut messages, &plan, &mut ask).unwrap();
    let asked = &asked.borrow()[0].1;
    assert!(asked.contains("user: start"));
    assert!(!asked.contains("[calls first"));
    assert!(asked.contains("older messages were left out"));
    assert!(asked.ends_with("focus on: keep the file names"));
}

#[test]
fn a_shared_request_sends_only_the_messages_before_the_kept_ones() {
    let mut messages = conversation();
    let whole = messages.clone();
    let asked = RefCell::new(Vec::new());
    let mut ask = scripted(vec![Ok("<summary>s</summary>")], &asked);
    assert_eq!(shrink(&mut messages, &shared(plan(4)), &mut ask), Ok(true));
    assert_eq!(asked.borrow()[0].0, 3);
    assert_eq!(messages[1..], whole[3..]);
}

#[test]
fn a_shared_summary_that_succeeds_costs_one_call() {
    let mut messages = conversation();
    let asked = RefCell::new(Vec::new());
    let mut ask = scripted(vec![Ok("<summary>s</summary>")], &asked);
    assert_eq!(shrink(&mut messages, &shared(plan(0)), &mut ask), Ok(true));
    assert_eq!(asked.borrow().len(), 1);
    assert_eq!(asked.borrow()[0].0, 5);
}

#[test]
fn a_malformed_shared_summary_is_asked_once_more_of_the_transcript_with_the_reason() {
    let mut messages = conversation();
    let asked = RefCell::new(Vec::new());
    let replies = vec![Ok("<summary>half"), Ok("<summary>whole</summary>")];
    let mut ask = scripted(replies, &asked);
    assert_eq!(shrink(&mut messages, &shared(plan(0)), &mut ask), Ok(true));
    let asked = asked.borrow();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[1].0, 0);
    assert!(asked[1].1.starts_with("user: one"), "{}", asked[1].1);
    assert!(asked[1].1.contains("rejected: the summary was cut off"));
}

#[test]
fn a_shared_call_that_fails_is_followed_by_one_transcript_call_without_a_reason() {
    let mut messages = conversation();
    let asked = RefCell::new(Vec::new());
    let replies = vec![Err("the summary called a tool"), Ok("<summary>s</summary>")];
    let mut ask = scripted(replies, &asked);
    assert_eq!(shrink(&mut messages, &shared(plan(0)), &mut ask), Ok(true));
    let asked = asked.borrow();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[1].0, 0);
    assert!(
        !asked[1].1.contains("previous reply was rejected"),
        "{}",
        asked[1].1
    );
}

#[test]
fn two_failed_calls_end_the_compaction_and_leave_the_conversation_alone() {
    let mut messages = conversation();
    let before = messages.clone();
    let asked = RefCell::new(Vec::new());
    let replies = vec![Err("refused"), Ok("  "), Ok("<summary>s</summary>")];
    let mut ask = scripted(replies, &asked);
    let failed = shrink(&mut messages, &shared(plan(0)), &mut ask).unwrap_err();
    assert!(failed.contains("try /compact again"), "{failed}");
    assert_eq!(asked.borrow().len(), 2);
    assert_eq!(messages, before);
}

#[test]
fn a_rendered_compaction_makes_at_most_two_calls_and_sends_no_history() {
    let mut messages = conversation();
    let asked = RefCell::new(Vec::new());
    let replies = vec![Ok("<summary>"), Ok("<summary>"), Ok("<summary>s</summary>")];
    assert!(shrink(&mut messages, &plan(0), &mut scripted(replies, &asked)).is_err());
    assert_eq!(asked.borrow().len(), 2);
    assert!(asked.borrow().iter().all(|(history, _)| *history == 0));
}

#[test]
fn a_compaction_cancelled_during_its_first_call_makes_no_second_one() {
    let mut messages = conversation();
    let stopped = Cell::new(false);
    let mut calls = 0;
    let plan = Plan {
        cancelled: &|| stopped.get(),
        ..shared(plan(0))
    };
    let failed = shrink(&mut messages, &plan, &mut |_, _| {
        calls += 1;
        stopped.set(true);
        Ok("<summary>".to_string())
    })
    .unwrap_err();
    assert!(failed.contains("cancelled"), "{failed}");
    assert_eq!(calls, 1);
}

#[test]
fn a_compaction_cancelled_before_it_starts_makes_no_call() {
    let mut messages = conversation();
    let asked = RefCell::new(Vec::new());
    let plan = Plan {
        cancelled: &|| true,
        ..plan(0)
    };
    assert!(shrink(&mut messages, &plan, &mut scripted(Vec::new(), &asked)).is_err());
    assert!(asked.borrow().is_empty());
}
