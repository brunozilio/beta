use super::hooks;
use crate::hooks::reminders::testing::{Bed, Still, fired_in, woke};
use crate::mail::{Letter, Mail};
use sdk::hook::{Ending, Event};
use sdk::ports::Files;
use sdk::{Block, Message, Role};
use testkit::Memory;

fn mail(files: &Memory) -> Mail<'_> {
    Mail {
        files,
        home: "/home",
    }
}

fn fire(bed: &Bed, event: &Event, still: &Still) -> sdk::HookResult {
    fired_in(&hooks("/home"), &bed.ctx(), event, (true, still))
}

fn turn_end() -> Event<'static> {
    Event::TurnEnd {
        outcome: Ending::Answered("done"),
        began_ms: 0,
        asked: 0,
        first_edit_ms: None,
        calls: &[],
    }
}

fn letter(text: &str) -> Letter {
    Letter {
        from: "100-aaaaaa".to_string(),
        text: text.to_string(),
        outside: false,
    }
}

#[test]
fn a_session_wears_a_badge_with_its_task_and_a_closed_one_keeps_it_only_with_messages() {
    let bed = Bed::default();
    let still = Still::default();
    *still.metadata.lock().unwrap() = json::parse(r#"{"task":"PROJ-1"}"#).unwrap();
    fire(&bed, &Event::SessionStart { resumed: false }, &still);
    let badge = mail(&bed.disk).badge("session").unwrap();
    assert_eq!(badge.workspace, "/work");
    assert_eq!(badge.task.as_deref(), Some("PROJ-1"));
    assert!(badge.open);
    fire(&bed, &turn_end(), &still);
    fire(&bed, &Event::SessionEnd, &still);
    assert!(mail(&bed.disk).badge("session").is_none());
    fire(&bed, &Event::SessionStart { resumed: true }, &still);
    let talked = Still {
        messages: vec![Message {
            role: Role::User,
            blocks: vec![Block::Text("hi".to_string())],
        }],
        ..Still::default()
    };
    fire(&bed, &Event::SessionEnd, &talked);
    let closed = mail(&bed.disk).badge("session").unwrap();
    assert!(!closed.open);
}

#[test]
fn a_letter_arrives_with_the_next_message_or_tool_result_marked_as_no_approval() {
    let bed = Bed::default();
    let still = Still::default();
    fire(&bed, &Event::SessionStart { resumed: false }, &still);
    mail(&bed.disk)
        .send(&letter("tests are green"), "session", "1-a")
        .unwrap();
    let message = Message {
        role: Role::User,
        blocks: Vec::new(),
    };
    let submitted = Event::UserPromptSubmit {
        text: "anything new?",
        message: &message,
        room: sdk::hook::Room::default(),
    };
    let told = fire(&bed, &submitted, &still).context.unwrap_or_default();
    assert!(told.contains("tests are green") && told.contains("not the person"));
    assert!(told.contains("SendMessage to 100-aaaaaa"));
    assert_eq!(
        bed.screen.notes(),
        ["A message arrived from session 100-aaaaaa"]
    );
    assert!(fire(&bed, &submitted, &still).context.is_none());
    mail(&bed.disk)
        .send(&letter("stop and wait"), "session", "2-b")
        .unwrap();
    let past = crate::hooks::reminders::testing::past("Read", "{}", true);
    let after = Event::PostToolUse {
        past: &past,
        text: "read",
    };
    let told = fire(&bed, &after, &still).context.unwrap_or_default();
    assert!(told.contains("stop and wait"), "{told}");
}

#[test]
fn a_waiting_session_wakes_for_a_letter_and_tells_those_who_watch_it() {
    let bed = Bed::default();
    let still = Still::default();
    let mail = mail(&bed.disk);
    mail.present("200-watcher", "/work", 0, None).unwrap();
    fire(&bed, &Event::SessionStart { resumed: false }, &still);
    mail.watch_idle("session", "200-watcher").unwrap();
    assert!(woke(&fire(&bed, &Event::Idle, &still)).is_empty());
    let told = mail.take("200-watcher");
    assert_eq!(told.len(), 1);
    assert!(told[0].text.contains("is now idle, waiting for its person"));
    fire(&bed, &Event::Idle, &still);
    assert!(mail.take("200-watcher").is_empty());
    mail.send(&letter("review is done"), "session", "3-c")
        .unwrap();
    let woken = woke(&fire(&bed, &Event::Idle, &still));
    assert_eq!(woken.len(), 1);
    assert!(woken[0].contains("review is done"));
    assert!(!bed.disk.exists("/home/agents/mail/session/3-c.json"));
}
