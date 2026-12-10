use super::Session;
use super::room::Room;
use crate::compact::{self, Plan};
use crate::engine::Engine;
use crate::mask;
use sdk::{Message, Refusal, Show};

impl<'a> Session<'a> {
    pub fn compact(&mut self, focus: &str) -> Result<bool, Refusal> {
        let texts = self.parts.prompts;
        let plan = Plan {
            keep: 0,
            budget: self.budget(),
            focus: Some(focus),
            texts: &texts,
            shared: true,
        };
        let mut messages = std::mem::take(&mut self.messages);
        let done = self.with_engine(|engine| shrunk(engine, &mut messages, &plan));
        self.messages = messages;
        let compacted = done??;
        if compacted {
            self.log().rewrite(&self.id, &self.messages)?;
            self.used = compact::estimate(&self.messages);
        }
        Ok(compacted)
    }
}

pub(super) fn shrunk(
    engine: &Engine,
    messages: &mut Vec<Message>,
    plan: &Plan,
) -> Result<bool, Refusal> {
    if plan.shared {
        let shared = compact::shrink(messages, plan, &mut |history, instructions| {
            engine.summarize_shared(history, instructions)
        });
        if shared.is_ok() {
            return shared;
        }
    }
    let rendered = Plan {
        shared: false,
        ..*plan
    };
    compact::shrink(messages, &rendered, &mut |_, transcript| {
        engine.summarize(transcript)
    })
}

pub(super) fn fitted(
    engine: &Engine,
    messages: &mut Vec<Message>,
    room: &Room,
    note: &str,
    shared: bool,
) -> bool {
    let plan = Plan {
        keep: room.keep,
        budget: room.budget,
        focus: None,
        texts: &engine.parts.prompts,
        shared,
    };
    let front = engine.host.front;
    match shrunk(engine, messages, &plan) {
        Ok(true) => {
            front.show(&Show::Note(note));
            true
        }
        Ok(false) => false,
        Err(refusal) => {
            front.show(&Show::Note(&format!("Compaction skipped: {refusal}")));
            false
        }
    }
}

pub(super) fn masked(engine: &Engine, messages: &mut [Message], room: &Room) -> u64 {
    let texts = &engine.parts.prompts;
    let plan = mask::Plan {
        used: room.used,
        from: room.mask,
        gain: room.gain,
        hidden: texts.hidden,
    };
    let freed = mask::mask(messages, &plan);
    if freed > 0 {
        engine.host.front.show(&Show::Note(texts.masked));
    }
    freed
}
