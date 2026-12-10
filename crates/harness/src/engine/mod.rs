mod agent_tool;
mod agents_tool;
mod hooked;
mod inner;
mod message_tool;
mod rules;
mod skill_tool;
mod threads;

pub use inner::Inner;
pub use threads::Threads;

use crate::gate::Gate;
use crate::hooks::Hook;
use crate::mail::Mail;
use crate::session::{Host, Parts};
use agent_tool::AgentTool;
use agents_tool::AgentsTool;
use message_tool::MessageTool;
use rules::Rules;
use runtime::{Job, Link, Outcome, ask, run};
use sdk::{
    Agent, Block, Cache, Config, Ctx, Front, Intent, Message, Mode, Model, Provider, Refusal,
    Reminder, Role, Settings, Show, Style, Tool, ToolCtx, Turn,
};
use skill_tool::SkillTool;
use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};

const MAX_TOKENS: u64 = 32_000;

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
    pub effort: &'a str,
    pub style: Option<&'a dyn Style>,
    pub conversation: &'a str,
    pub hooks: &'a [Hook],
    pub gate: &'a RefCell<Gate>,
    pub mode: &'a AtomicUsize,
    pub config: RefCell<Config>,
    pub threads: &'a RefCell<Threads>,
}

struct Kit<'e> {
    helper: AgentTool<'e>,
    message: MessageTool<'e>,
    agents: AgentsTool<'e>,
    skill: SkillTool<'e>,
}

impl<'e> Kit<'e> {
    fn new(engine: &'e Engine<'e>) -> Self {
        Kit {
            helper: AgentTool { engine },
            message: MessageTool { engine },
            agents: AgentsTool { engine },
            skill: SkillTool {
                parts: engine.parts,
            },
        }
    }

    fn add<'k>(&'k self, tools: &mut Vec<&'k dyn Tool>, part: Part, engine: &Engine) {
        if part == Part::Aside {
            tools.clear();
            return;
        }
        if part == Part::Main {
            if !engine.parts.helpers().is_empty() {
                tools.push(&self.helper);
            }
            tools.push(&self.message);
            tools.push(&self.agents);
        }
        if !engine.parts.skills.is_empty() {
            tools.push(&self.skill);
        }
    }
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

    pub(crate) fn model_for(&self, tier: Option<&str>) -> (Option<&Model>, &str) {
        let provider = self.provider.info().id;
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
    ) -> Result<Outcome, Refusal> {
        let main = part == Part::Main;
        let host = self.host;
        let ctx = ctx(host, &self.settings);
        let tool_ctx = tool_ctx(host, front);
        let kit = Kit::new(self);
        let mut tools = self.parts.offered(agent);
        kit.add(&mut tools, part, self);
        let helpers: &[Box<dyn Agent>] = if main { self.parts.helpers() } else { &[] };
        let rules = crate::prompt::rules(host.files, &host.root);
        let prompt = crate::prompt::Prompt {
            root: &host.root,
            rules: &rules,
            helpers,
            skills: &self.parts.skills,
            delegated: !main,
            style: self
                .style
                .filter(|_| main)
                .map_or("", |style| style.instructions()),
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
            effort: self.effort,
            max_tokens: MAX_TOKENS,
            conversation: self.conversation,
            cache: part.cache(),
            tools: &tools,
            ctx: &tool_ctx,
        };
        let mut rules = Rules::new(self, main, agent.read_only());
        run(&job, &self.config, messages, &mut rules)
    }

    pub fn reply(&self, messages: &mut Vec<Message>, part: Part) -> Result<Outcome, Refusal> {
        let main = self.parts.agents[0].as_ref();
        self.work(main, self.host.front, messages, part)
    }

    pub fn summarize(&self, prompt: &str) -> Result<String, Refusal> {
        let quick = Quick {
            tier: None,
            system: crate::compact::SUMMARIZER,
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
            max_tokens: MAX_TOKENS,
            intent: Some(Intent {
                cache: Some(Cache::None),
                key: None,
            }),
            conversation: String::new(),
        };
        let quiet = Inner::new(self.host.front, quick.label);
        let reply = ask(&link, &self.config, &turn, &quiet)?;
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
