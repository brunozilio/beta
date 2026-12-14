use super::room::Room;
use crate::engine::{Engine, user};
use runtime::Outcome;
use sdk::hook::{Ending, Event, Update};
use sdk::{Block, Message, Refusal, Show};

pub(super) fn submitted(
    engine: &Engine,
    messages: &[Message],
    blocks: &mut Vec<Block>,
) -> Result<(), Refusal> {
    if !engine.hooked("UserPromptSubmit") {
        return Ok(());
    }
    let text = match blocks.first() {
        Some(Block::Text(text)) => Some(text.as_str()),
        _ => None,
    };
    let message = user(blocks.clone());
    let event = Event::UserPromptSubmit {
        text: text.unwrap_or_default(),
        message: &message,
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
    Ok(())
}

pub(super) fn replaced(
    engine: &Engine,
    messages: &mut Vec<Message>,
    room: &Room,
    refused: bool,
) -> bool {
    let event = Event::ContextFull {
        used: room.used,
        limit: room.limit,
        window: room.window,
        refused,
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
    let Some(replace) = answer.messages else {
        return Ok(false);
    };
    if let Err(problem) = replace.applied(messages) {
        let note = format!("A hook's compaction was not used: {problem}");
        engine.host.front.show(&Show::Note(&note));
        return Ok(false);
    }
    rewritten(engine, messages, "hook");
    Ok(true)
}

pub(super) fn rewritten(engine: &Engine, messages: &[Message], by: &str) {
    let event = Event::ConversationRewritten { messages, by };
    engine.fire(&engine.seat(messages), &event);
}

pub(super) fn ended(engine: &Engine, messages: &[Message], result: &Result<Outcome, Refusal>) {
    let outcome = match result {
        Ok(outcome) if outcome.cancelled => Ending::Cancelled,
        Ok(outcome) => Ending::Answered(&outcome.text),
        Err(refusal) => Ending::Failed(&refusal.message),
    };
    let event = Event::TurnEnd { outcome };
    engine.fire(&engine.seat(messages), &event);
}
