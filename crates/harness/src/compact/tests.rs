use super::{Plan, estimate, shrink, summary};
use json::Value;
use sdk::{Block, Message, Refusal, Role};
use std::cell::{Cell, RefCell};
use testkit::PROMPTS;

fn plan(keep: u64) -> Plan<'static> {
    Plan {
        keep,
        budget: 0,
        focus: None,
        texts: &PROMPTS,
        shared: false,
        cancelled: &|| false,
    }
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

fn result(content: &str) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::ToolResult {
            id: "id".to_string(),
            content: content.to_string(),
            is_error: false,
            images: None,
        }],
    }
}

fn replying(reply: &'static str) -> impl FnMut(&[Message], &str) -> Result<String, Refusal> {
    move |_, _| Ok(reply.to_string())
}

#[test]
fn older_messages_become_one_summary_and_the_recent_ones_stay_verbatim() {
    let mut messages = vec![
        user(&"a".repeat(400)),
        answer(&"b".repeat(400)),
        user("second"),
        answer("done"),
    ];
    let asked = RefCell::new(String::new());
    let compacted = shrink(&mut messages, &plan(10), &mut |_, prompt| {
        asked.replace(prompt.to_string());
        Ok("<analysis>a</analysis><summary>Did the first part</summary>".to_string())
    })
    .unwrap();
    assert!(compacted);
    assert_eq!(messages.len(), 2);
    assert!(
        matches!(&messages[0].blocks[0], Block::Reminder(text) if text.contains("Did the first part"))
    );
    assert_eq!(messages[1], answer("done"));
    assert!(asked.borrow().starts_with("user: aaaa"));
    assert!(asked.borrow().contains("user: second"));
}

#[test]
fn a_tool_result_is_never_separated_from_its_call() {
    let mut messages = vec![user("look"), call("look"), result(&"x".repeat(800))];
    shrink(
        &mut messages,
        &plan(10),
        &mut replying("<summary>s</summary>"),
    )
    .unwrap();
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[1], call("look"));
    assert!(matches!(messages[2].blocks[0], Block::ToolResult { .. }));
}

#[test]
fn nothing_happens_when_there_is_nothing_older_to_summarize() {
    let mut messages = vec![user("hi")];
    let mut asked = 0;
    let compacted = shrink(&mut messages, &plan(0), &mut |_, _| {
        asked += 1;
        Ok(String::new())
    });
    assert_eq!(compacted, Ok(false));
    assert_eq!(asked, 0);
}

#[test]
fn a_cut_off_summary_is_asked_again_once_with_the_reason() {
    let mut messages = vec![user("one"), answer("two"), user("three"), answer("four")];
    let mut replies = vec!["<summary>half", "<summary>whole</summary>"].into_iter();
    let asked = RefCell::new(Vec::new());
    shrink(&mut messages, &plan(0), &mut |_, prompt| {
        asked.borrow_mut().push(prompt.to_string());
        Ok(replies.next().unwrap_or_default().to_string())
    })
    .unwrap();
    assert!(matches!(&messages[0].blocks[0], Block::Reminder(text) if text.contains("whole")));
    assert!(asked.borrow()[1].contains("rejected: the summary was cut off"));
}

#[test]
fn a_second_bad_summary_fails_and_leaves_the_conversation_alone() {
    let mut messages = vec![user("one"), answer("two"), user("three"), answer("four")];
    let before = messages.clone();
    let failed = shrink(&mut messages, &plan(0), &mut replying("  ")).unwrap_err();
    assert!(failed.message.contains("try /compact again"), "{failed}");
    assert_eq!(messages, before);
}

#[test]
fn the_focus_and_the_budget_shape_the_request() {
    let mut messages = vec![
        user("start"),
        call("first"),
        result(&"x".repeat(1_500)),
        call("second"),
        result("small"),
        answer("end"),
    ];
    let asked = RefCell::new(String::new());
    let plan = Plan {
        keep: 0,
        budget: 300,
        focus: Some("keep the file names"),
        ..plan(0)
    };
    shrink(&mut messages, &plan, &mut |_, prompt| {
        asked.replace(prompt.to_string());
        Ok("<summary>s</summary>".to_string())
    })
    .unwrap();
    let asked = asked.borrow();
    assert!(asked.contains("user: start"));
    assert!(!asked.contains("[calls first"));
    assert!(asked.contains("older messages were left out"));
    assert!(asked.ends_with("focus on: keep the file names"));
}

#[test]
fn long_tool_results_are_shortened_in_the_request() {
    let mut messages = vec![
        user("go"),
        call("read"),
        result(&"y".repeat(9_000)),
        answer("ok"),
    ];
    let asked = RefCell::new(String::new());
    shrink(&mut messages, &plan(0), &mut |_, prompt| {
        asked.replace(prompt.to_string());
        Ok("<summary>s</summary>".to_string())
    })
    .unwrap();
    assert!(asked.borrow().contains("7000 more bytes"));
}

fn shared(plan: Plan<'static>) -> Plan<'static> {
    Plan {
        shared: true,
        ..plan
    }
}

fn scripted(
    replies: Vec<Result<&'static str, &'static str>>,
    asked: &RefCell<Vec<(usize, String)>>,
) -> impl FnMut(&[Message], &str) -> Result<String, Refusal> {
    let mut replies = replies.into_iter();
    move |history, text| {
        asked.borrow_mut().push((history.len(), text.to_string()));
        match replies.next() {
            Some(Ok(reply)) => Ok(reply.to_string()),
            Some(Err(refused)) => Err(Refusal::from(refused.to_string())),
            None => Err(Refusal::from("no reply left".to_string())),
        }
    }
}

fn conversation() -> Vec<Message> {
    vec![
        user("one"),
        call("look"),
        result("seen"),
        answer("two"),
        user("three"),
        answer("four"),
    ]
}

#[test]
fn a_shared_request_sends_only_the_messages_before_the_kept_ones_and_the_instructions() {
    let mut messages = conversation();
    let whole = messages.clone();
    let seen = RefCell::new(Vec::new());
    let asked = RefCell::new(String::new());
    let plan = Plan {
        focus: Some("the names"),
        ..shared(plan(4))
    };
    shrink(&mut messages, &plan, &mut |history, text| {
        seen.replace(history.to_vec());
        asked.replace(text.to_string());
        Ok("<analysis>a</analysis><summary>s</summary>".to_string())
    })
    .unwrap();
    let kept = &whole[3..];
    assert_eq!(*seen.borrow(), whole[..3]);
    assert!(seen.borrow().iter().all(|message| !kept.contains(message)));
    assert_eq!(seen.borrow().last().map(|last| last.role), Some(Role::User));
    let asked = asked.borrow();
    assert_eq!(
        *asked,
        "summarizer text\n\nsummarize text\n\nThe user asked the summary to focus on: the names"
    );
    assert_eq!(messages[1..], *kept);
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
    assert!(matches!(&messages[0].blocks[0], Block::Reminder(text) if text.contains("whole")));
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
    assert!(!asked[1].1.contains("rejected"), "{}", asked[1].1);
}

#[test]
fn a_compaction_cancelled_during_its_first_call_makes_no_second_one() {
    let mut messages = conversation();
    let before = messages.clone();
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
    assert!(failed.message.contains("cancelled"), "{failed}");
    assert_eq!(calls, 1);
    assert_eq!(messages, before);
}

#[test]
fn a_compaction_cancelled_before_it_starts_makes_no_call() {
    let mut messages = conversation();
    let mut calls = 0;
    let plan = Plan {
        cancelled: &|| true,
        ..plan(0)
    };
    let failed = shrink(&mut messages, &plan, &mut |_, _| {
        calls += 1;
        Ok("<summary>s</summary>".to_string())
    });
    assert!(failed.is_err());
    assert_eq!(calls, 0);
}

#[test]
fn two_failed_calls_end_the_compaction_and_leave_the_conversation_alone() {
    let mut messages = conversation();
    let before = messages.clone();
    let asked = RefCell::new(Vec::new());
    let replies = vec![
        Err("the summary called a tool"),
        Ok("  "),
        Ok("<summary>s</summary>"),
    ];
    let mut ask = scripted(replies, &asked);
    let failed = shrink(&mut messages, &shared(plan(0)), &mut ask).unwrap_err();
    assert!(failed.message.contains("try /compact again"), "{failed}");
    assert_eq!(asked.borrow().len(), 2);
    assert_eq!(messages, before);
}

#[test]
fn a_rendered_compaction_makes_at_most_two_calls() {
    let mut messages = conversation();
    let before = messages.clone();
    let asked = RefCell::new(Vec::new());
    let replies = vec![Ok("<summary>"), Ok("<summary>"), Ok("<summary>s</summary>")];
    let mut ask = scripted(replies, &asked);
    assert!(shrink(&mut messages, &plan(0), &mut ask).is_err());
    assert_eq!(asked.borrow().len(), 2);
    assert!(asked.borrow().iter().all(|(history, _)| *history == 0));
    assert_eq!(messages, before);
}

#[test]
fn a_rendered_request_sends_no_history_and_the_transcript_as_text() {
    let mut messages = vec![user("one"), answer("two"), user("three"), answer("four")];
    let seen = RefCell::new(None);
    shrink(&mut messages, &plan(0), &mut |history, text| {
        seen.replace(Some((history.len(), text.starts_with("user: one"))));
        Ok("<summary>s</summary>".to_string())
    })
    .unwrap();
    assert_eq!(*seen.borrow(), Some((0, true)));
}

#[test]
fn summaries_are_checked_and_extracted() {
    assert_eq!(summary("<summary> ok </summary>"), Ok("ok".to_string()));
    assert_eq!(
        summary("<analysis>a</analysis>plain"),
        Ok("plain".to_string())
    );
    assert!(summary("<analysis>only thinking").is_err());
    assert!(summary("<summary>").is_err());
    assert!(summary("<analysis>a</analysis>").is_err());
}

#[test]
fn the_estimate_counts_four_bytes_a_token() {
    assert_eq!(estimate(&[user("abcd"), user("abcde")]), 1 + 2);
}

#[test]
fn the_estimate_counts_the_images_of_a_tool_result() {
    let mut shot = result("abcd");
    if let Block::ToolResult { images, .. } = &mut shot.blocks[0] {
        let image = sdk::Image {
            media_type: "image/png".to_string(),
            data: "AAAA".to_string(),
        };
        *images = Some(vec![image]);
    }
    assert_eq!(estimate(&[shot]), 1 + 1_500);
}
