use crate::ask::{Answered, Link, ask};
use crate::batch::results;
use crate::call::Call;
use crate::fold::Reply;
use json::Value;
use sdk::{
    Attempt, Block, Cache, Config, Decision, Front, Intent, Message, Past, Refusal, Role, Show,
    StopReason, Tool, ToolCtx, Turn,
};
use std::sync::Mutex;

const OUT_OF_ROOM: &str = "The answer hit the output limit and was cut.";
const REFUSED: &str = "The provider refused the answer and nothing of it was kept; send the request again in other words, or say what it is for.";
const SILENT: &str = "The model ended its turn without a word; ask it to go on.";

pub trait Control {
    fn rewrite(&mut self, _attempt: &Attempt) -> Option<Value> {
        None
    }

    fn judge(&mut self, attempt: &Attempt) -> Decision;

    fn always(&mut self, tool: &str);

    fn result(&mut self, _past: &Past, _text: &str) -> Option<String> {
        None
    }

    fn after(&mut self, past: Past, text: &str) -> Option<String>;

    fn groups(&mut self, _calls: &[Attempt]) -> Option<Vec<Vec<usize>>> {
        None
    }

    fn stopping(&mut self, text: &str) -> Option<String>;

    fn turn(&mut self, made: usize) -> Result<(), String>;

    fn calling(&mut self, _messages: &[Message]) {}

    fn stepped(&mut self, _messages: &[Message]) {}

    fn closing(&mut self) -> Option<String> {
        None
    }

    fn spent(&mut self, _started_ms: i64, _turn: &Turn, _answered: &Answered) {}

    fn ran(&mut self, _ran: &Ran) {}
}

pub struct Ran<'a> {
    pub id: &'a str,
    pub tool: &'a str,
    pub args: &'a Value,
    pub ok: bool,
    pub text: &'a str,
    pub started_ms: i64,
}

pub struct Job<'a> {
    pub link: Link<'a>,
    pub model: &'a str,
    pub system: &'a str,
    pub effort: &'a str,
    pub max_tokens: u64,
    pub conversation: &'a str,
    pub cache: Cache,
    pub tools: &'a [&'a dyn Tool],
    pub ctx: &'a ToolCtx<'a>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub text: String,
    pub input: u64,
    pub output: u64,
    pub cancelled: bool,
}

pub fn run(
    job: &Job,
    config: &Mutex<Config>,
    messages: &mut Vec<Message>,
    control: &mut dyn Control,
) -> Result<Outcome, Refusal> {
    let front = job.ctx.front;
    let mut outcome = Outcome::default();
    let mut made = 0;
    loop {
        if front.cancelled() {
            outcome.cancelled = true;
            return Ok(outcome);
        }
        if let Err(note) = control.turn(made) {
            front.show(&Show::Note(&note));
            outcome.text = note;
            return Ok(outcome);
        }
        made += 1;
        let started = job.ctx.clock.now_ms();
        let turn = job.turn(messages);
        let answered = ask(&job.link, config, &turn, front);
        control.spent(started, &turn, &answered);
        let mut reply = answered.reply?;
        outcome.input = reply.input;
        outcome.output += reply.output;
        front.show(&Show::Usage {
            input: reply.input,
            output: reply.output,
        });
        if reply.stop == StopReason::MaxTokens {
            front.show(&Show::Note(OUT_OF_ROOM));
        }
        if let Some(note) = unheard(&reply, front) {
            outcome.text = note.to_string();
            return Ok(outcome);
        }
        job.fit(&mut reply.blocks);
        let calls = calls_of(&reply.blocks);
        let said = text_of(&reply.blocks);
        if !reply.blocks.is_empty() {
            messages.push(message(Role::Assistant, reply.blocks));
        }
        if !calls.is_empty() {
            control.calling(messages);
            let mut blocks = results(job, &calls, control);
            if let Some(note) = control.closing() {
                close(&mut blocks, &note);
            }
            messages.push(message(Role::User, blocks));
            control.stepped(messages);
            continue;
        }
        control.stepped(messages);
        if front.cancelled() {
            continue;
        }
        match control.stopping(&said) {
            Some(feedback) => messages.push(message(Role::User, vec![Block::Reminder(feedback)])),
            None => {
                outcome.text = said;
                return Ok(outcome);
            }
        }
    }
}

fn unheard(reply: &Reply, front: &dyn Front) -> Option<&'static str> {
    if reply.stop == StopReason::Refusal {
        front.show(&Show::Note(REFUSED));
        return Some(REFUSED);
    }
    let silent = calls_of(&reply.blocks).is_empty() && text_of(&reply.blocks).trim().is_empty();
    if silent && !front.cancelled() {
        front.show(&Show::Note(SILENT));
    }
    None
}

fn close(blocks: &mut [Block], note: &str) {
    let last = blocks.iter_mut().rev().find_map(|block| match block {
        Block::ToolResult { content, .. } => Some(content),
        _ => None,
    });
    if let Some(content) = last {
        content.push_str("\n\n");
        content.push_str(note);
    }
}

fn message(role: Role, blocks: Vec<Block>) -> Message {
    Message { role, blocks }
}

fn calls_of(blocks: &[Block]) -> Vec<Call> {
    let call = |block: &Block| match block {
        Block::ToolUse { id, name, input } => Some(Call {
            id: id.clone(),
            name: name.clone(),
            input: input.clone(),
        }),
        _ => None,
    };
    blocks.iter().filter_map(call).collect()
}

fn text_of(blocks: &[Block]) -> String {
    let mut said = Vec::new();
    for block in blocks {
        if let Block::Text(text) = block {
            said.push(text.as_str());
        }
    }
    said.join("\n")
}

impl Job<'_> {
    fn fit(&self, blocks: &mut [Block]) {
        for block in blocks {
            if let Block::ToolUse { name, input, .. } = block
                && let Some(fixed) = self.fitted(name, input)
            {
                *input = fixed;
            }
        }
    }

    pub fn turn(&self, messages: &[Message]) -> Turn {
        Turn {
            model: self.model.to_string(),
            system: self.system.to_string(),
            messages: messages.to_vec(),
            tools: crate::listed::specs(self.tools),
            effort: self.effort.to_string(),
            max_tokens: self.max_tokens,
            intent: Some(Intent {
                cache: Some(self.cache),
                key: (!self.conversation.is_empty()).then(|| self.conversation.to_string()),
            }),
            conversation: self.conversation.to_string(),
        }
    }
}
#[cfg(test)]
mod tests;
