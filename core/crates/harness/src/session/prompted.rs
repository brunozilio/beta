use crate::engine::{Engine, user};
use sdk::hook::{Event, Replace, Room, Update};
use sdk::{Block, Message, Refusal, Show};

pub(super) fn submitted(
    engine: &Engine,
    messages: &mut Vec<Message>,
    blocks: &mut Vec<Block>,
    room: Room,
) -> Result<bool, Refusal> {
    if !engine.hooked("UserPromptSubmit") {
        return Ok(false);
    }
    let text = match blocks.first() {
        Some(Block::Text(text)) => Some(text.as_str()),
        _ => None,
    };
    let message = user(blocks.clone());
    let event = Event::UserPromptSubmit {
        text: text.unwrap_or_default(),
        message: &message,
        room,
    };
    let answer = engine.fire(&engine.seat(messages), &event);
    if let Some(reason) = answer.block {
        return Err(Refusal::from(reason));
    }
    if let (Some(Update::Prompt(text)), Some(Block::Text(first))) =
        (answer.update, blocks.first_mut())
    {
        *first = text;
    }
    blocks.extend(answer.context.map(Block::Reminder));
    Ok(answer
        .messages
        .is_some_and(|replace| applied(engine, messages, &replace)))
}

pub(super) fn replaced(engine: &Engine, messages: &mut Vec<Message>, room: &Room) -> bool {
    let event = Event::ContextFull {
        used: room.used,
        window: room.window,
    };
    hooked(engine, messages, &event).unwrap_or(false)
}

pub(super) fn hooked(
    engine: &Engine,
    messages: &mut Vec<Message>,
    event: &Event,
) -> Result<bool, String> {
    let answer = engine.fire(&engine.seat(messages), event);
    if let Some(reason) = answer.block {
        return Err(reason);
    }
    Ok(answer
        .messages
        .is_some_and(|replace| applied(engine, messages, &replace)))
}

fn applied(engine: &Engine, messages: &mut Vec<Message>, replace: &Replace) -> bool {
    if let Err(problem) = replace.applied(messages) {
        let note = format!("A hook's replacement of the conversation was not used: {problem}");
        engine.host.front.show(&Show::Note(&note));
        return false;
    }
    rewritten(engine, messages, "hook");
    true
}

pub(super) fn rewritten(engine: &Engine, messages: &[Message], by: &str) {
    let event = Event::ConversationRewritten { messages, by };
    engine.fire(&engine.seat(messages), &event);
}
