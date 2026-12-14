use super::{Group, PROMPT, START, SYSTEM, Settings, Task, appended, context, first};
use crate::hooks::reminders::testing::{Bed, Still, fired, fired_in};
use sdk::hook::{Event, Update};
use sdk::{Block, Message, Role};
use std::sync::{Arc, Mutex};

fn counting(settings: &Settings) -> super::Reminded {
    Group::sharing("counted", (), settings.clone())
        .main(PROMPT, |_, ctx, _| {
            context(Some(format!("first: {}", first(ctx))))
        })
        .on(SYSTEM, |_, _, event| {
            appended(event, Some("kept".to_string()))
        })
        .done()
}

fn prompt(text: &str) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::Text(text.to_string())],
    }
}

#[test]
fn a_reminder_turned_off_by_name_answers_nothing_until_it_is_turned_on_again() {
    let bed = Bed::default();
    let settings = Settings::default();
    let reminded = counting(&settings);
    let message = prompt("hi");
    let event = Event::UserPromptSubmit {
        text: "hi",
        message: &message,
    };
    let said = fired(&reminded.hooks, &bed.ctx(), &event, true);
    assert_eq!(said.context.as_deref(), Some("first: true"));
    reminded
        .reminder
        .configure(&json::parse(r#"{"reminders":{"counted":false}}"#).unwrap());
    assert!(fired(&reminded.hooks, &bed.ctx(), &event, true).is_empty());
    reminded
        .reminder
        .configure(&json::parse(r#"{"reminders":false}"#).unwrap());
    assert!(fired(&reminded.hooks, &bed.ctx(), &event, true).is_empty());
    reminded.reminder.configure(&json::Value::Null);
    assert!(!fired(&reminded.hooks, &bed.ctx(), &event, true).is_empty());
}

#[test]
fn a_new_conversation_starts_every_reminder_again_even_one_turned_off() {
    let bed = Bed::default();
    let settings = Settings::default();
    settings.set(&json::parse(r#"{"reminders":false}"#).unwrap());
    let begun = Arc::new(Mutex::new(0));
    let reminded = Group::sharing("counted", Arc::clone(&begun), settings)
        .on(START, |begun, _, _| {
            *begun.lock().unwrap() += 1;
            None
        })
        .done();
    let start = Event::SessionStart { resumed: false };
    fired(&reminded.hooks, &bed.ctx(), &start, true);
    assert_eq!(*begun.lock().unwrap(), 1);
    assert_eq!(reminded.reminder.name(), "counted");
}

#[test]
fn a_message_after_the_first_is_told_the_conversation_is_under_way() {
    let bed = Bed::default();
    let reminded = counting(&Settings::default());
    let message = prompt("again");
    let event = Event::UserPromptSubmit {
        text: "again",
        message: &message,
    };
    let still = Still {
        messages: vec![prompt("before")],
        ..Still::default()
    };
    let said = fired_in(&reminded.hooks, &bed.ctx(), &event, (true, &still));
    assert_eq!(said.context.as_deref(), Some("first: false"));
    assert!(fired(&reminded.hooks, &bed.ctx(), &event, false).is_empty());
}

#[test]
fn a_system_prompt_text_is_added_after_the_prompt_built_so_far() {
    let bed = Bed::default();
    let reminded = counting(&Settings::default());
    let event = Event::SystemPrompt { system: "base" };
    let said = fired(&reminded.hooks, &bed.ctx(), &event, false);
    assert_eq!(
        said.update,
        Some(Update::System("base\n\nkept".to_string()))
    );
}

#[test]
fn the_task_a_reminder_keeps_is_what_its_switch_tells_the_harness() {
    let task = Task::default();
    let reminded = Group::new("tasked", ()).tasked(task.clone()).done();
    assert_eq!(reminded.reminder.task(), None);
    task.set(Some("ABC-1".to_string()));
    assert_eq!(reminded.reminder.task().as_deref(), Some("ABC-1"));
    assert!(reminded.hooks.is_empty());
}
