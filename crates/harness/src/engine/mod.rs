mod advisor_tool;
mod agent_tool;
mod agents_tool;
mod detach;
mod hooked;
mod inner;
mod isolated;
mod job;
mod kit;
mod message_tool;
mod meter;
mod part;
mod place;
mod reading;
mod rules;
mod saving;
mod side;
mod skill_tool;
mod threads;
mod web_tool;

pub use detach::{Task, task_path};
pub use inner::Inner;
pub use part::Part;
pub use place::Place;
pub(crate) use place::{MAIN, placed, tool_ctx};
pub use reading::Begun;
pub use threads::Threads;

use crate::gate::Gate;
use crate::hooks::Hook;
use crate::mail::Mail;
use crate::session::{Host, Parts, Told};
use crate::spend::Spend;
use rules::Rules;
use runtime::{Link, Outcome, ask, run};
use sdk::settings::MAX_OUTPUT_TOKENS;
use sdk::{
    Agent, Block, Cache, Config, Ctx, Front, Intent, Message, Mode, Model, Provider, Refusal,
    Reminder, Role, Settings, Show, Style, ToolCtx, Turn,
};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

pub fn ctx<'a>(host: &'a Host<'a>, settings: &'a Settings) -> Ctx<'a> {
    Ctx {
        settings,
        platform: &host.platform,
        http: host.http,
        clock: host.clock,
        random: host.random,
        browser: host.browser,
        callback: host.callback,
    }
}

pub fn user(blocks: Vec<Block>) -> Message {
    Message {
        role: Role::User,
        blocks,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Activity {
    pub asked: u64,
    pub first_edit: Option<i64>,
}

pub struct Quick<'a> {
    pub tier: Option<&'a str>,
    pub system: &'a str,
    pub messages: Vec<Message>,
    pub label: &'a str,
}

pub struct Engine<'a> {
    pub parts: &'a Parts,
    pub reminders: Vec<&'a dyn Reminder>,
    pub begun: Begun,
    pub host: &'a Host<'a>,
    pub provider: &'a dyn Provider,
    pub settings: Settings,
    pub model: Option<&'a Model>,
    pub model_id: &'a str,
    pub models: &'a [Model],
    pub small: &'a str,
    pub execute: &'a str,
    pub review: &'a str,
    pub effort: &'a str,
    pub small_effort: &'a str,
    pub style: Option<&'a dyn Style>,
    pub language: &'a str,
    pub background: bool,
    pub conversation: &'a str,
    pub hooks: &'a [Hook],
    pub gate: &'a Mutex<Gate>,
    pub mode: &'a AtomicUsize,
    pub config: Mutex<Config>,
    pub threads: &'a Mutex<Threads>,
    pub spend: &'a Mutex<Spend>,
    pub seen: Mutex<Vec<Message>>,
    pub advisor: bool,
    pub(crate) told: &'a Told,
    pub trail: crate::trace::Trail,
    pub kept: AtomicUsize,
    pub activity: Mutex<Activity>,
}

impl Engine<'_> {
    pub(crate) fn mode(&self) -> &dyn Mode {
        self.parts.mode_at(self.mode.load(Ordering::SeqCst))
    }

    pub(crate) fn mode_change(&self) -> Option<String> {
        let at = self.mode.load(Ordering::SeqCst);
        self.told.mode_change(self.parts, at)
    }

    pub(crate) fn remind(
        &self,
        each: impl Fn(&dyn Reminder, &ToolCtx) -> Option<String>,
    ) -> Vec<String> {
        let ctx = tool_ctx(self.host, self.host.front);
        let reminders = self.reminders.iter();
        reminders
            .filter_map(|reminder| each(*reminder, &ctx))
            .collect()
    }

    pub(crate) fn mail(&self) -> Mail<'_> {
        Mail {
            files: self.host.files,
            home: &self.host.home,
        }
    }

    pub(crate) fn letters(&self) -> Vec<String> {
        let letters = self.mail().take(self.conversation);
        for letter in &letters {
            self.host.front.show(&Show::Note(&format!(
                "A message arrived from session {}",
                letter.from
            )));
        }
        letters.iter().map(|letter| letter.note()).collect()
    }

    fn chosen<'s>(&'s self, provider: &str, id: &'s str) -> Option<(Option<&'s Model>, &'s str)> {
        let (owner, bare) = id.split_once(':')?;
        if owner != provider || bare.is_empty() {
            return None;
        }
        let listed = self.models.iter().find(|model| model.id == id);
        Some((listed, listed.map_or(bare, |model| model.bare_id())))
    }

    fn effort_for<'e>(&'e self, tier: Option<&str>, own: Option<&'e str>) -> &'e str {
        match tier {
            Some("small" | "explore") => self.small_effort,
            _ => own.unwrap_or(self.effort),
        }
    }

    pub(crate) fn model_for(&self, tier: Option<&str>) -> (Option<&Model>, &str) {
        let provider = self.provider.info().id;
        let chosen = match tier {
            Some("small" | "explore") => self.small,
            Some("execute") => self.execute,
            Some("review") => self.review,
            _ => "",
        };
        if let Some(found) = self.chosen(provider, chosen) {
            return found;
        }
        let routing = self.provider.routing();
        let wanted = tier.and_then(|tier| {
            let found = routing.tier_models.iter().find(|(name, _)| *name == tier);
            found.map(|(_, id)| *id)
        });
        let listed = wanted.and_then(|id| {
            self.models
                .iter()
                .find(|model| model.provider == provider && model.bare_id() == id)
        });
        match listed {
            Some(model) => (Some(model), model.bare_id()),
            None => (self.model, self.model_id),
        }
    }

    pub fn work(
        &self,
        agent: &dyn Agent,
        front: &dyn Front,
        messages: &mut Vec<Message>,
        part: Part,
        who: &str,
    ) -> Result<Outcome, Refusal> {
        self.work_in(agent, front, messages, (part, who), &Place::default())
    }

    pub(crate) fn work_in(
        &self,
        agent: &dyn Agent,
        front: &dyn Front,
        messages: &mut Vec<Message>,
        (part, who): (Part, &str),
        place: &Place,
    ) -> Result<Outcome, Refusal> {
        let main = part == Part::Main;
        self.with_job(agent, front, (part, who), place, |job| {
            let mut rules = Rules::new(self, front, main, agent.read_only(), who);
            run(job, &self.config, messages, &mut rules)
        })?
    }

    fn output_limit(&self, model: Option<&Model>) -> Result<u64, Refusal> {
        let declared = model
            .and_then(|found| found.capabilities.as_ref())
            .and_then(|caps| caps.max_output_tokens);
        let configured = || self.settings.get(MAX_OUTPUT_TOKENS).parse().ok();
        declared.or_else(configured).ok_or_else(|| {
            Refusal::from(format!(
                "the model declares no output limit; set {MAX_OUTPUT_TOKENS} under settings for {} in the settings file /status names",
                self.provider.info().id
            ))
        })
    }

    fn context(&self, ctx: &ToolCtx, main: bool) -> String {
        let reminders = self.reminders.iter();
        let texts: Vec<String> = reminders
            .filter_map(|each| each.system(ctx, main))
            .collect();
        texts.join("\n\n")
    }

    pub fn reply(&self, messages: &mut Vec<Message>) -> Result<Outcome, Refusal> {
        let main = self.parts.agents[0].as_ref();
        self.work(main, self.host.front, messages, Part::Main, "main")
    }

    pub fn summarize(&self, prompt: &str) -> Result<String, Refusal> {
        let quick = Quick {
            tier: None,
            system: self.parts.prompts.summarizer,
            messages: vec![user(vec![Block::Text(prompt.to_string())])],
            label: "compact",
        };
        self.once(quick)
    }

    pub fn once(&self, quick: Quick) -> Result<String, Refusal> {
        let ctx = ctx(self.host, &self.settings);
        let (model, model_id) = self.model_for(quick.tier);
        let link = Link {
            provider: self.provider,
            ctx: &ctx,
            model,
            veil: self.parts.veil.as_deref(),
        };
        let turn = Turn {
            model: model_id.to_string(),
            system: quick.system.to_string(),
            messages: quick.messages,
            tools: Vec::new(),
            effort: self.effort_for(quick.tier, None).to_string(),
            max_tokens: self.output_limit(model)?,
            intent: Some(Intent {
                cache: Some(Cache::None),
                key: None,
            }),
            conversation: String::new(),
        };
        let quiet = Inner::new(self.host.front, quick.label);
        let reply = self.called(quick.label, &turn, || {
            ask(&link, &self.config, &turn, &quiet)
        })?;
        Ok(side::said(&reply.blocks))
    }
}
