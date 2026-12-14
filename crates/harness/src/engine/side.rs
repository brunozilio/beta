use super::{Engine, Inner, Part, Place, user};
use runtime::{Outcome, Reply, ask};
use sdk::{Block, Front, Message, Refusal, Role, Show, Turn};

const COMPACT: &str = "compact";

pub(super) fn said(blocks: &[Block]) -> String {
    let texts = blocks.iter().filter_map(|block| match block {
        Block::Text(text) => Some(text.as_str()),
        _ => None,
    });
    texts.collect::<Vec<_>>().join("\n")
}

fn called(blocks: &[Block]) -> bool {
    blocks
        .iter()
        .any(|block| matches!(block, Block::ToolUse { .. }))
}

fn asking(older: &[Message], instructions: &str) -> Vec<Message> {
    let mut messages = older.to_vec();
    let asked = Block::Reminder(instructions.to_string());
    match messages.last_mut() {
        Some(last) if last.role == Role::User => last.blocks.push(asked),
        _ => messages.push(user(vec![asked])),
    }
    messages
}

impl Engine<'_> {
    pub(super) fn shared(
        &self,
        messages: &[Message],
        label: &str,
        front: &dyn Front,
        place: &Place,
    ) -> Result<(Turn, Reply), Refusal> {
        let main = self.parts.agents[0].as_ref();
        self.with_job(main, front, (Part::Main, super::MAIN), place, |job| {
            let turn = job.turn(messages);
            let reply = self.called(label, &turn, || ask(&job.link, &self.config, &turn, front));
            reply.map(|reply| (turn, reply))
        })?
    }

    pub fn aside(&self, messages: &[Message]) -> Result<Outcome, Refusal> {
        let front = self.host.front;
        let (_, reply) = self.shared(messages, "aside", front, &Place::default())?;
        front.show(&Show::Usage {
            input: reply.input,
            output: reply.output,
        });
        let mut text = said(&reply.blocks);
        if text.is_empty() && called(&reply.blocks) {
            text = self.parts.prompts.aside_tools.to_string();
            front.show(&Show::Note(&text));
        }
        Ok(Outcome {
            text,
            input: reply.input,
            output: reply.output,
            cancelled: front.cancelled(),
        })
    }

    pub fn summarize_shared(
        &self,
        older: &[Message],
        instructions: &str,
    ) -> Result<String, Refusal> {
        let messages = asking(older, instructions);
        let quiet = Inner::new(self.host.front, COMPACT);
        let (_, reply) = self.shared(&messages, COMPACT, &quiet, &Place::default())?;
        if called(&reply.blocks) {
            return Ok(String::new());
        }
        Ok(said(&reply.blocks))
    }
}

#[cfg(test)]
mod tests;
