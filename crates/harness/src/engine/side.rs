use super::{Engine, Part, Place};
use runtime::{Outcome, Reply, ask};
use sdk::{Block, Front, Message, Refusal, Show, Turn};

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
            text = crate::notes::ASIDE_TOOLS.to_string();
            front.show(&Show::Note(&text));
        }
        Ok(Outcome {
            text,
            input: reply.input,
            output: reply.output,
            cancelled: front.cancelled(),
        })
    }
}
