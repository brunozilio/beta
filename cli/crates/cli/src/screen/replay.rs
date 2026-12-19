use super::Screen;
use super::ops::Op;
use sdk::{Block, Message, Role, Show};
use std::collections::HashMap;
use std::io::Write;

type Called<'a> = HashMap<&'a str, &'a str>;

impl<W: Write + Send + 'static> Screen<W> {
    pub fn replay(&self, messages: &[Message], tallies: &[(usize, String)]) -> Result<(), String> {
        self.play(Op::Clear)?;
        let mut called = Called::new();
        for (at, message) in messages.iter().enumerate() {
            if let Some(said) = asked(message) {
                self.play(Op::EndTurn)?;
                self.play(Op::Echo(said.to_string()))?;
            }
            for block in &message.blocks {
                let event = shown(message.role, block, &mut called);
                if let Some(op) = event.and_then(|event| self.shown(&event)) {
                    self.play(op)?;
                }
            }
            if let Some((_, said)) = tallies.iter().find(|(after, _)| *after == at) {
                self.play(Op::EndTurn)?;
                self.play(Op::Print(said.clone()))?;
            }
        }
        self.play(Op::EndTurn)
    }
}

fn asked(message: &Message) -> Option<&str> {
    if message.role != Role::User {
        return None;
    }
    message.blocks.iter().find_map(|block| match block {
        Block::Text(text) => Some(text.as_str()),
        _ => None,
    })
}

fn shown<'a>(role: Role, block: &'a Block, called: &mut Called<'a>) -> Option<Show<'a>> {
    match block {
        Block::Text(text) if role == Role::Assistant => Some(Show::Text(text)),
        Block::Thinking { text, .. } => Some(Show::Thinking(text)),
        Block::ToolUse { id, name, input } => {
            called.insert(id, name);
            Some(Show::Call {
                id,
                name,
                args: input,
                preview: None,
            })
        }
        Block::ToolResult {
            id,
            content,
            is_error,
            ..
        } => called.get(id.as_str()).map(|name| Show::Result {
            id,
            name,
            ok: !is_error,
            text: content,
            preview: None,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
