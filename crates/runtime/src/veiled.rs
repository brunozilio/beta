use sdk::front::Request;
use sdk::veil::{CLOSE, OPEN, hide_value, reveal_value};
use sdk::{Answer, Block, Front, Message, Question, Show, Turn, Veil, Verdict};
use std::sync::Mutex;

const LONGEST_CODE: usize = 32;

pub fn hide(veil: &dyn Veil, turn: &Turn) -> Turn {
    let mut hidden = turn.clone();
    hidden.system = veil.hide(&turn.system);
    hidden.messages = turn
        .messages
        .iter()
        .map(|each| message(veil, each))
        .collect();
    hidden
}

fn message(veil: &dyn Veil, message: &Message) -> Message {
    let block = |block: &Block| match block {
        Block::Text(text) => Block::Text(veil.hide(text)),
        Block::Reminder(text) => Block::Reminder(veil.hide(text)),
        Block::ToolUse { id, name, input } => Block::ToolUse {
            id: id.clone(),
            name: name.clone(),
            input: hide_value(veil, input),
        },
        Block::ToolResult {
            id,
            content,
            is_error,
            images,
        } => Block::ToolResult {
            id: id.clone(),
            content: veil.hide(content),
            is_error: *is_error,
            images: images.clone(),
        },
        other => other.clone(),
    };
    Message {
        role: message.role,
        blocks: message.blocks.iter().map(block).collect(),
    }
}

pub fn reveal(veil: &dyn Veil, blocks: Vec<Block>) -> Vec<Block> {
    let block = |block: Block| match block {
        Block::Text(text) => Block::Text(veil.reveal(&text)),
        Block::ToolUse { id, name, input } => Block::ToolUse {
            id,
            name,
            input: reveal_value(veil, &input),
        },
        other => other,
    };
    blocks.into_iter().map(block).collect()
}

pub struct Revealing<'a> {
    pub front: &'a dyn Front,
    pub veil: &'a dyn Veil,
    held: Mutex<(String, String)>,
}

impl<'a> Revealing<'a> {
    pub fn new(front: &'a dyn Front, veil: &'a dyn Veil) -> Revealing<'a> {
        Revealing {
            front,
            veil,
            held: Mutex::new((String::new(), String::new())),
        }
    }

    pub fn flush(&self) {
        let (text, thinking) = std::mem::take(&mut *crate::held::held(&self.held));
        if !text.is_empty() {
            self.front.show(&Show::Text(&self.veil.reveal(&text)));
        }
        if !thinking.is_empty() {
            self.front
                .show(&Show::Thinking(&self.veil.reveal(&thinking)));
        }
    }

    fn piece(&self, thinking: bool, piece: &str) -> Option<String> {
        let mut held = crate::held::held(&self.held);
        let kept = if thinking { &mut held.1 } else { &mut held.0 };
        kept.push_str(piece);
        let cut = open_tail(kept);
        let ready: String = kept.drain(..cut).collect();
        (!ready.is_empty()).then(|| self.veil.reveal(&ready))
    }
}

fn open_tail(text: &str) -> usize {
    match text.rfind(OPEN) {
        Some(at) if !text[at..].contains(CLOSE) && text.len() - at <= LONGEST_CODE => at,
        _ => text.len(),
    }
}

impl Front for Revealing<'_> {
    fn show(&self, event: &Show) {
        match event {
            Show::Text(piece) => {
                if let Some(ready) = self.piece(false, piece) {
                    self.front.show(&Show::Text(&ready));
                }
            }
            Show::Thinking(piece) => {
                if let Some(ready) = self.piece(true, piece) {
                    self.front.show(&Show::Thinking(&ready));
                }
            }
            other => self.front.show(other),
        }
    }

    fn approve(&self, request: &Request) -> Answer {
        self.front.approve(request)
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        self.front.ask(questions)
    }

    fn review(&self, plan: &str) -> Verdict {
        self.front.review(plan)
    }

    fn review_pages(&self, pages: &[(String, String)]) -> Verdict {
        self.front.review_pages(pages)
    }

    fn cancelled(&self) -> bool {
        self.front.cancelled()
    }

    fn attended(&self) -> bool {
        self.front.attended()
    }

    fn stopped(&self, id: &str) -> bool {
        self.front.stopped(id)
    }

    fn heard(&self, id: &str) -> Vec<String> {
        self.front.heard(id)
    }
}

#[cfg(test)]
mod tests;
