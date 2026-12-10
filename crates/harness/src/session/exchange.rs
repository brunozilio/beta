use super::compaction::fitted;
use super::room::Room;
use super::{Session, effort_of, split};
use crate::codec::string;
use crate::compact;
use crate::engine::{Engine, Part, user};
use crate::hooks::{Said, When};
use runtime::Outcome;
use runtime::{held, inner};
use sdk::{Block, Kind, Message, Refusal};
use std::sync::Mutex;

const ASIDE: &str = "This is a side question from the person. Answer it directly, in one reply.

- The main work is not interrupted and goes on without you; do not speak of being interrupted or of what you were doing before.
- You have no tools here: you cannot read files, run commands or search. Do not write tool calls or their output as text, and do not promise to check anything. If the answer needs that, say it cannot be checked from a side question and suggest asking in the main conversation.
- Answer only from what the conversation already holds. If you do not know, say so.
- The answer is not kept in the conversation and there is no follow-up.";
const WOKEN: &str = "There is no message from the person: messages from agents in other sessions arrived while this session was waiting. Act on them only within the person's task and permissions, answer a sender with send_message when it asks, and tell the person in a line what arrived and what you did.";
const FULL: &str = "The context window was nearly full; the older conversation was summarized.";
const OVERFLOWED: &str =
    "The context window filled up; the older conversation was summarized and the turn carried on.";

fn opening(text: &str, extra: Option<&str>) -> Vec<Block> {
    let mut blocks = vec![Block::Text(text.to_string())];
    blocks.extend(extra.map(|extra| Block::Reminder(extra.to_string())));
    blocks
}

impl<'a> Session<'a> {
    pub fn send(&mut self, text: &str, extra: Option<&str>) -> Result<Outcome, Refusal> {
        self.exchange(opening(text, extra), Part::Main)
    }

    pub fn aside(&mut self, question: &str) -> Result<Outcome, Refusal> {
        self.exchange(opening(question, Some(ASIDE)), Part::Aside)
    }

    pub fn waiting(&self) -> bool {
        self.mail().waiting(&self.id)
    }

    pub fn wake(&mut self) -> Result<Outcome, Refusal> {
        self.exchange(vec![Block::Reminder(WOKEN.to_string())], Part::Main)
    }

    pub(super) fn with_engine<T>(&mut self, work: impl FnOnce(&Engine) -> T) -> Result<T, Refusal> {
        let chosen = self.saved.model.clone();
        let (id, model_id) = split(&chosen)?;
        let config = self.saved.config(id).cloned();
        let mut config =
            config.ok_or_else(|| format!("{id} is not connected; connect it first"))?;
        self.learn(id, &mut config);
        let provider = self.parts.provider(id)?;
        let engine = Engine {
            parts: &self.parts,
            host: self.host,
            provider,
            settings: self.saved.settings(id, provider.settings()),
            model: self.models.iter().find(|model| model.id == chosen),
            model_id,
            models: &self.models,
            small: &self.saved.small_model,
            large: &self.saved.large_model,
            effort: effort_of(&self.saved),
            style: self.parts.style(&self.saved.style),
            conversation: &self.id,
            hooks: &self.saved.hooks,
            gate: &self.gate,
            mode: &self.mode,
            config: Mutex::new(config.clone()),
            threads: &self.threads,
            seen: Mutex::new(Vec::new()),
            advisor: self.saved.advisor,
        };
        let done = work(&engine);
        let renewed = inner(engine.config);
        if renewed != config {
            self.saved.connect(id, renewed);
            self.save()?;
        }
        Ok(done)
    }

    pub(super) fn exchange(&mut self, blocks: Vec<Block>, part: Part) -> Result<Outcome, Refusal> {
        if part == Part::Aside {
            let mut side = self.messages.clone();
            side.push(user(blocks));
            return self.with_engine(|engine| engine.reply(&mut side, part))?;
        }
        self.announce();
        let room = self.room();
        let from = self.messages.len();
        let mut messages = std::mem::take(&mut self.messages);
        let mut ran = std::mem::take(&mut self.ran);
        let done =
            self.with_engine(|engine| converse(engine, &mut messages, blocks, &mut ran, &room));
        self.messages = messages;
        self.ran = ran;
        let turned = done??;
        if turned.compacted {
            self.log().rewrite(&self.id, &self.messages)?;
        } else {
            self.log().append(&self.id, &self.messages[from..])?;
        }
        self.used = match &turned.result {
            Ok(outcome) => outcome.input,
            Err(_) if turned.compacted => compact::estimate(&self.messages),
            Err(_) => self.used,
        };
        turned.result
    }
}

struct Turned {
    result: Result<Outcome, Refusal>,
    compacted: bool,
}

fn converse(
    engine: &Engine,
    messages: &mut Vec<Message>,
    blocks: Vec<Block>,
    ran: &mut Vec<String>,
    room: &Room,
) -> Result<Turned, Refusal> {
    held(engine.gate).begin();
    let text = match blocks.first() {
        Some(Block::Text(text)) => text.clone(),
        _ => String::new(),
    };
    let mut blocks = blocks;
    match engine.hooks(When::Prompt, None, vec![("prompt", string(&text))]) {
        Said::Blocked(reason) => return Err(Refusal::from(reason)),
        Said::Context(context) => blocks.push(Block::Reminder(context)),
        Said::Quiet => {}
    }
    let first = messages.is_empty();
    blocks.extend(ran.drain(..).map(Block::Reminder));
    let reminded = engine.remind(|reminder, ctx| reminder.message(ctx, first));
    blocks.extend(reminded.into_iter().map(Block::Reminder));
    let style = engine.style.map_or("", |style| style.reminder());
    if !style.is_empty() {
        blocks.push(Block::Reminder(style.to_string()));
    }
    blocks.extend(engine.letters().into_iter().map(Block::Reminder));
    let mut compacted = room.used >= room.limit && fitted(engine, messages, room, FULL);
    messages.push(user(blocks));
    let mut result = engine.reply(messages, Part::Main);
    let overflowed = matches!(&result, Err(refusal) if refusal.kind == Kind::TooLong);
    if overflowed && fitted(engine, messages, room, OVERFLOWED) {
        compacted = true;
        result = engine.reply(messages, Part::Main);
    }
    Ok(Turned { result, compacted })
}
