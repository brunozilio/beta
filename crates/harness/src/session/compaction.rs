use super::Session;
use super::prompted::{hooked, rewritten};
use super::room::Room;
use crate::engine::Engine;
use crate::mask;
use sdk::{Message, Refusal, Show};

impl<'a> Session<'a> {
    pub fn compact(&mut self, focus: &str) -> Result<bool, Refusal> {
        let window = self.window();
        let mut messages = std::mem::take(&mut self.messages);
        let event = sdk::hook::Event::Compact { focus, window };
        let by_hook = self.with_engine(|engine| hooked(engine, &mut messages, &event));
        self.messages = messages;
        if !by_hook?.map_err(Refusal::from)? {
            return Ok(false);
        }
        self.log().rewrite(&self.id, &self.messages)?;
        self.used = sdk::estimate(&self.messages);
        Ok(true)
    }
}

pub(super) fn masked(engine: &Engine, messages: &mut [Message], room: &Room) -> u64 {
    let plan = mask::Plan {
        used: room.used,
        from: room.mask,
        gain: room.gain,
        hidden: crate::notes::HIDDEN,
    };
    let freed = mask::mask(messages, &plan);
    if freed > 0 {
        engine.host.front.show(&Show::Note(crate::notes::MASKED));
        rewritten(engine, messages, "mask");
    }
    freed
}
