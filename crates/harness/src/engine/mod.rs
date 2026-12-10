mod advisor_tool;
mod agent_tool;
mod agents_tool;
mod hooked;
mod inner;
mod kit;
mod message_tool;
mod meter;
mod rules;
mod skill_tool;
mod threads;

pub use inner::Inner;
pub use threads::Threads;

use crate::gate::Gate;
use crate::hooks::Hook;
use crate::mail::Mail;
use crate::session::{Host, Parts};
use crate::spend::Spend;
use rules::Rules;
use runtime::{Job, Link, Outcome, ask, run};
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

fn tool_ctx<'a>(host: &'a Host<'a>, front: &'a dyn Front) -> ToolCtx<'a> {
    ToolCtx {
        root: &host.root,
        files: host.files,
        shell: host.shell,
        front,
        http: host.http,
        clock: host.clock,
        random: host.random,
    }
}

pub fn user(blocks: Vec<Block>) -> Message {
    Message {
        role: Role::User,
        blocks,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Main,
    Helper,
    Aside,
}

impl Part {
    fn cache(self) -> Cache {
        match self {
            Part::Main => Cache::Long,
            Part::Helper => Cache::Short,
            Part::Aside => Cache::None,
        }
    }
}

pub struct Quick<'a> {
    pub tier: Option<&'a str>,
    pub system: &'a str,
    pub messages: Vec<Message>,
    pub label: &'a str,
}

pub struct Engine<'a> {
    pub parts: &'a Parts,
    pub host: &'a Host<'a>,
    pub provider: &'a dyn Provider,
    pub settings: Settings,
    pub model: Option<&'a Model>,
    pub model_id: &'a str,
    pub models: &'a [Model],
    pub small: &'a str,
    pub large: &'a str,
    pub effort: &'a str,
    pub style: Option<&'a dyn Style>,
    pub conversation: &'a str,
    pub hooks: &'a [Hook],
    pub gate: &'a Mutex<Gate>,
    pub mode: &'a AtomicUsize,
    pub config: Mutex<Config>,
    pub threads: &'a Mutex<Threads>,
    pub spend: &'a Mutex<Spend>,
    pub seen: Mutex<Vec<Message>>,
    pub advisor: bool,
}

impl Engine<'_> {
    pub(crate) fn mode(&self) -> &dyn Mode {
        self.parts.mode_at(self.mode.load(Ordering::SeqCst))
    }

    pub(crate) fn remind(
        &self,
        each: impl Fn(&dyn Reminder, &ToolCtx) -> Option<String>,
    ) -> Vec<String> {
        let ctx = tool_ctx(self.host, self.host.front);
        let reminders = self.parts.reminders.iter();
        reminders
            .filter_map(|reminder| each(reminder.as_ref(), &ctx))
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

    pub(crate) fn model_for(&self, tier: Option<&str>) -> (Option<&Model>, &str) {
        let provider = self.provider.info().id;
        let chosen = match tier {
            Some("small" | "explore") => self.small,
            Some("plan") => self.large,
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
        let main = part == Part::Main;
        let host = self.host;
        let ctx = ctx(host, &self.settings);
        let tool_ctx = tool_ctx(host, front);
        let kit = kit::Kit::new(self);
        let mut tools = self.parts.offered(agent);
        kit.add(&mut tools, part, self);
        let helpers: &[Box<dyn Agent>] = if main { self.parts.helpers() } else { &[] };
        let context = self.context(&tool_ctx);
        let prompt = crate::prompt::Prompt {
            root: &host.root,
            context: &context,
            helpers,
            skills: &self.parts.skills,
            delegated: !main,
            style: self
                .style
                .filter(|_| main)
                .map_or("", |style| style.instructions()),
            advisor: main && self.advisor,
            texts: &self.parts.prompts,
        };
        let system = crate::prompt::system(agent, self.mode(), &prompt);
        let (model, model_id) = self.model_for(agent.tier());
        let job = Job {
            link: Link {
                provider: self.provider,
                ctx: &ctx,
                model,
            },
            model: model_id,
            system: &system,
            effort: agent.effort().unwrap_or(self.effort),
            max_tokens: self.output_limit(model)?,
            conversation: self.conversation,
            cache: part.cache(),
            tools: &tools,
            ctx: &tool_ctx,
        };
        let mut rules = Rules::new(self, main, agent.read_only(), who, model_id);
        run(&job, &self.config, messages, &mut rules)
    }

    fn output_limit(&self, model: Option<&Model>) -> Result<u64, Refusal> {
        let declared = model
            .and_then(|found| found.capabilities.as_ref())
            .and_then(|caps| caps.max_output_tokens);
        let configured = || self.settings.get(MAX_OUTPUT_TOKENS).parse().ok();
        declared.or_else(configured).ok_or_else(|| {
            Refusal::from(format!(
                "the model declares no output limit; set {MAX_OUTPUT_TOKENS} under settings for {} in config.json",
                self.provider.info().id
            ))
        })
    }

    fn context(&self, ctx: &ToolCtx) -> String {
        let reminders = self.parts.reminders.iter();
        let texts: Vec<String> = reminders.filter_map(|each| each.system(ctx)).collect();
        texts.join("\n\n")
    }

    pub fn reply(&self, messages: &mut Vec<Message>, part: Part) -> Result<Outcome, Refusal> {
        let main = self.parts.agents[0].as_ref();
        let who = if part == Part::Aside { "aside" } else { "main" };
        self.work(main, self.host.front, messages, part, who)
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
        };
        let turn = Turn {
            model: model_id.to_string(),
            system: quick.system.to_string(),
            messages: quick.messages,
            tools: Vec::new(),
            effort: self.effort.to_string(),
            max_tokens: self.output_limit(model)?,
            intent: Some(Intent {
                cache: Some(Cache::None),
                key: None,
            }),
            conversation: String::new(),
        };
        let quiet = Inner::new(self.host.front, quick.label);
        let reply = ask(&link, &self.config, &turn, &quiet)?;
        self.spent(quick.label, model_id, &reply.usage);
        let texts = reply.blocks.iter().filter_map(|block| match block {
            Block::Text(text) => Some(text.as_str()),
            _ => None,
        });
        Ok(texts.collect::<Vec<_>>().join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::Part;
    use sdk::Cache;

    #[test]
    fn the_main_conversation_caches_long_helpers_short_and_an_aside_not_at_all() {
        assert_eq!(Part::Main.cache(), Cache::Long);
        assert_eq!(Part::Helper.cache(), Cache::Short);
        assert_eq!(Part::Aside.cache(), Cache::None);
    }
}
