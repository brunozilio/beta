use super::compaction::{fitted, masked};
use super::prompted::{ended, replaced, submitted};
use super::room::Room;
use super::{Session, effort_of, small_effort_of, split};
use crate::codec::string;
use crate::compact;
use crate::engine::{Activity, Begun, Engine, tool_ctx, user};
use crate::hooks::{Said, When};
use crate::switches::heard;
use crate::trace::{Scope, Trace, Trail};
use runtime::Outcome;
use runtime::{held, inner};
use sdk::{Block, Image, Kind, Message, Refusal, Show};
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;

fn opening(text: &str, extra: Option<&str>) -> Vec<Block> {
    let mut blocks = vec![Block::Text(text.to_string())];
    blocks.extend(extra.map(|extra| Block::Reminder(extra.to_string())));
    blocks
}

impl<'a> Session<'a> {
    pub fn send(&mut self, text: &str, extra: Option<&str>) -> Result<Outcome, Refusal> {
        self.send_with(text, extra, Vec::new())
    }

    pub fn send_with(
        &mut self,
        text: &str,
        extra: Option<&str>,
        images: Vec<Image>,
    ) -> Result<Outcome, Refusal> {
        let mut blocks = opening(text, extra);
        let at = 1.min(blocks.len());
        blocks.splice(at..at, images.into_iter().map(Block::Image));
        self.exchange(text, |session| session.answer(blocks))
    }

    pub fn aside(&mut self, question: &str) -> Result<Outcome, Refusal> {
        let mut side = self.messages.clone();
        side.push(user(opening(question, Some(self.parts.prompts.aside))));
        self.exchange(question, |session| {
            session.with_engine(|engine| engine.aside(&side))?
        })
    }

    pub fn waiting(&self) -> bool {
        self.mail().idle(
            &self.id,
            "is now idle, waiting for its person",
            &self.letter_name(),
        );
        let ctx = tool_ctx(self.host, self.host.front);
        let reminders = heard(&self.parts.reminders, self.saved.reminders.as_ref());
        let hooked = self.idle();
        hooked
            || self.mail().waiting(&self.id)
            || reminders.iter().any(|reminder| reminder.waiting(&ctx))
    }

    pub fn wake(&mut self) -> Result<Outcome, Refusal> {
        let woken = self.parts.prompts.woken;
        let mut blocks = vec![Block::Reminder(woken.to_string())];
        blocks.extend(self.woken().into_iter().map(Block::Reminder));
        self.exchange(woken, |session| session.answer(blocks))
    }

    pub(super) fn with_engine<T>(&mut self, work: impl FnOnce(&Engine) -> T) -> Result<T, Refusal> {
        let chosen = self.saved.model.clone();
        let (id, model_id) = split(&chosen)?;
        let config = self.saved.config(id).cloned();
        let mut config =
            config.ok_or_else(|| format!("{id} is not connected; connect it first"))?;
        self.learn(id, &mut config);
        let provider = self.parts.provider(id)?;
        let begun = Begun {
            at_ms: self.host.clock.now_ms(),
            from: held(&self.spend).count(),
            window: self.window(),
        };
        let engine = Engine {
            parts: &self.parts,
            reminders: heard(&self.parts.reminders, self.saved.reminders.as_ref()),
            begun,
            host: self.host,
            provider,
            settings: self.saved.settings(id, provider.settings()),
            model: self.models.iter().find(|model| model.id == chosen),
            model_id,
            models: &self.models,
            small: &self.saved.small_model,
            execute: &self.saved.execute_model,
            review: &self.saved.review_model,
            effort: effort_of(&self.saved),
            small_effort: small_effort_of(&self.saved),
            style: self.parts.style(&self.saved.style),
            language: &self.saved.language,
            background: self.background,
            conversation: &self.id,
            hooks: &self.saved.hooks,
            gate: &self.gate,
            mode: &self.mode,
            config: Mutex::new(config.clone()),
            threads: &self.threads,
            spend: &self.spend,
            seen: Mutex::new(Vec::new()),
            trail: Trail::new(self.message.clone()),
            advisor: self.saved.advisor,
            told: &self.told,
            kept: AtomicUsize::new(0),
            activity: Mutex::new(Activity::default()),
            metadata: &self.hooked.metadata,
            woken: &self.hooked.woken,
            turn: self.hooked.turns,
        };
        let done = work(&engine);
        let renewed = inner(engine.config);
        if renewed != config {
            self.saved.keep(id, renewed);
            self.save()?;
        }
        Ok(done)
    }

    fn exchange(
        &mut self,
        prompt: &str,
        work: impl FnOnce(&mut Self) -> Result<Outcome, Refusal>,
    ) -> Result<Outcome, Refusal> {
        let opened = Trace::new(self.host, &self.id).open(&Scope::default());
        self.message = opened.scope.clone();
        let done = work(self);
        self.message = Scope::default();
        let name = self.parts.agents[0].name().to_string();
        let trace = Trace::new(self.host, &self.id).on(self.parts.task());
        trace.agent(opened, &name, prompt, &done);
        if let Some(problem) = trace.export() {
            self.host.front.show(&Show::Note(&problem));
        }
        done
    }

    fn answer(&mut self, blocks: Vec<Block>) -> Result<Outcome, Refusal> {
        self.announce();
        self.hooked.turns += 1;
        let mut blocks = blocks;
        blocks.extend(self.settled().into_iter().map(Block::Reminder));
        let room = self.room();
        let opened = self.opened();
        let mut messages = std::mem::take(&mut self.messages);
        let mut ran = std::mem::take(&mut self.ran);
        let done =
            self.with_engine(|engine| converse(engine, &mut messages, blocks, &mut ran, &room));
        self.messages = messages;
        self.ran = ran;
        let turned = done??;
        self.announce();
        self.measured(&opened, turned.activity, &turned.result);
        self.used = match &turned.result {
            Ok(outcome) => outcome.input,
            Err(_) if turned.rewritten => compact::estimate(&self.messages),
            Err(_) => self.used,
        };
        turned.result
    }
}

struct Turned {
    result: Result<Outcome, Refusal>,
    rewritten: bool,
    activity: Activity,
}

fn converse(
    engine: &Engine,
    messages: &mut Vec<Message>,
    blocks: Vec<Block>,
    ran: &mut Vec<String>,
    room: &Room,
) -> Result<Turned, Refusal> {
    held(engine.gate).begin();
    let mut blocks = blocks;
    submitted(engine, messages, &mut blocks)?;
    let text = match blocks.first() {
        Some(Block::Text(text)) => text.clone(),
        _ => String::new(),
    };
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
    let freed = masked(engine, messages, room);
    let full = room.used.saturating_sub(freed) >= room.limit;
    let compacted = full
        && (replaced(engine, messages, room, false)
            || fitted(engine, messages, room, engine.parts.prompts.full, true));
    let mut rewritten = compacted || freed > 0;
    if rewritten {
        engine.rewrite(messages)?;
    } else {
        engine.saved_up_to(messages.len());
    }
    messages.push(user(blocks));
    let mut result = engine.reply(messages);
    let overflowed = matches!(&result, Err(refusal) if refusal.kind == Kind::TooLong);
    let overflowed = overflowed
        && (replaced(engine, messages, room, true)
            || fitted(
                engine,
                messages,
                room,
                engine.parts.prompts.overflowed,
                false,
            ));
    if overflowed {
        rewritten = true;
        engine.rewrite(messages)?;
        result = engine.reply(messages);
    }
    engine.keep(messages)?;
    ended(engine, messages, &result);
    let activity = *held(&engine.activity);
    Ok(Turned {
        result,
        rewritten,
        activity,
    })
}
