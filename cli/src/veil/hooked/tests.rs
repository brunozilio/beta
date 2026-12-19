use super::hooks;
use crate::hooks::reminders::testing::{Bed, fired};
use crate::veil::Veil;
use crate::veil::text::NOTE;
use sdk::hook::{Event, Stream, Update};
use sdk::{Block, Message, Role};

const TOKEN: &str = "ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH";

#[test]
fn the_model_gets_codes_and_the_note_and_the_person_gets_the_values() {
    let bed = Bed::default();
    let hooks = hooks(Veil::new("k", &json::Value::Null));
    let prompt = Event::SystemPrompt {
        system: "base",
        agents: &[],
        skills: &[],
    };
    let noted = fired(&hooks, &bed.ctx(), &prompt, true).update;
    assert_eq!(noted, Some(Update::System(format!("base\n\n{NOTE}"))));
    let messages = [Message {
        role: Role::User,
        blocks: vec![Block::Text(format!("deploy with {TOKEN}"))],
    }];
    let asked = Event::ModelRequest {
        system: TOKEN,
        messages: &messages,
    };
    let Some(Update::Request { system, messages }) = fired(&hooks, &bed.ctx(), &asked, true).update
    else {
        panic!("the request was not changed");
    };
    let code = system.unwrap();
    assert!(code.starts_with("⟦secret:"), "{code}");
    assert_eq!(
        messages.unwrap()[0].blocks[0],
        Block::Text(format!("deploy with {code}"))
    );
    let piece = Event::ModelStream {
        kind: Stream::Text,
        text: &code,
        last: true,
    };
    let shown = fired(&hooks, &bed.ctx(), &piece, true).update;
    assert_eq!(shown, Some(Update::Text(TOKEN.to_string())));
    let off = json::parse(r#"{"hide_sensitive":false}"#).unwrap();
    fired(
        &hooks,
        &bed.ctx(),
        &Event::SettingsSaved {
            config: &off,
            changed: true,
        },
        true,
    );
    assert!(fired(&hooks, &bed.ctx(), &prompt, true).is_empty());
}

#[test]
fn thinking_shows_the_values_while_the_model_s_own_text_is_kept() {
    let bed = Bed::default();
    let hooks = hooks(Veil::new("k", &json::Value::Null));
    let messages = [Message {
        role: Role::User,
        blocks: vec![Block::Text(TOKEN.to_string())],
    }];
    let asked = Event::ModelRequest {
        system: "",
        messages: &messages,
    };
    let Some(Update::Request { messages, .. }) = fired(&hooks, &bed.ctx(), &asked, true).update
    else {
        panic!("the request was not changed");
    };
    let Block::Text(code) = messages.unwrap()[0].blocks[0].clone() else {
        panic!("the text was not kept as text");
    };
    let piece = Event::ModelStream {
        kind: Stream::Thinking,
        text: &code,
        last: true,
    };
    let shown = fired(&hooks, &bed.ctx(), &piece, true).update;
    assert_eq!(shown, Some(Update::Shown(TOKEN.to_string())));
}
