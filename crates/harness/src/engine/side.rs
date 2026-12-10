use super::{Engine, Inner, Part, user};
use runtime::{Outcome, Reply, ask};
use sdk::{Block, Front, Message, Refusal, Role, Show};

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
        older: &[Message],
        instructions: &str,
    ) -> Result<String, Refusal> {
        let messages = asking(older, instructions);
        let quiet = Inner::new(self.host.front, COMPACT);
        let reply = self.shared(&messages, COMPACT, &quiet)?;
        if called(&reply.blocks) {
            return Err(Refusal::from(CALLED.to_string()));
        }
        Ok(said(&reply.blocks))
    }
}

#[cfg(test)]
mod tests {
    use super::asking;
    use sdk::{Block, Message, Role};

    fn said(role: Role, text: &str) -> Message {
        Message {
            role,
            blocks: vec![Block::Text(text.to_string())],
        }
    }

    #[test]
    fn the_instructions_join_the_last_user_message_so_roles_still_alternate() {
        let older = vec![
            said(Role::User, "one"),
            said(Role::Assistant, "two"),
            said(Role::User, "three"),
        ];
        let asked = asking(&older, "summarize");
        assert_eq!(asked[..2], older[..2]);
        assert_eq!(asked.len(), 3);
        assert_eq!(
            asked[2].blocks,
            vec![
                Block::Text("three".to_string()),
                Block::Reminder("summarize".to_string())
            ]
        );
    }

    #[test]
    fn the_instructions_are_a_user_message_of_their_own_after_an_answer() {
        let older = vec![said(Role::User, "one"), said(Role::Assistant, "two")];
        let asked = asking(&older, "summarize");
        assert_eq!(asked[..2], older[..]);
        assert_eq!(asked[2].role, Role::User);
        assert_eq!(
            asked[2].blocks,
            vec![Block::Reminder("summarize".to_string())]
        );
    }
}
