use super::{Engine, Inner, Part, user};
use runtime::{Outcome, Reply, ask};
use sdk::{Block, Front, Message, Refusal, Show};

const COMPACT: &str = "compact";
const CALLED: &str =
    "the summary called a tool instead of answering; summarize the transcript instead";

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
    fn shared(
        &self,
        messages: &[Message],
        label: &str,
        front: &dyn Front,
    ) -> Result<Reply, Refusal> {
        let main = self.parts.agents[0].as_ref();
        self.with_job(main, front, Part::Main, |job| {
            let turn = job.turn(messages);
            self.called(label, job.model, || {
                ask(&job.link, &self.config, &turn, front)
            })
        })?
    }

    pub fn aside(&self, messages: &[Message]) -> Result<Outcome, Refusal> {
        let front = self.host.front;
        let reply = self.shared(messages, "aside", front)?;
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
        history: &[Message],
        instructions: &str,
    ) -> Result<String, Refusal> {
        let mut messages = history.to_vec();
        messages.push(user(vec![Block::Text(instructions.to_string())]));
        let quiet = Inner::new(self.host.front, COMPACT);
        let reply = self.shared(&messages, COMPACT, &quiet)?;
        if called(&reply.blocks) {
            return Err(Refusal::from(CALLED.to_string()));
        }
        Ok(said(&reply.blocks))
    }
}
