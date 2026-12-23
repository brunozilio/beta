mod account;
mod agent_tool;
mod choosing;
mod consult;
mod firing;
mod hooked;
mod inner;
mod instance;
mod job;
mod kit;
mod lent;
mod meter;
mod part;
mod place;
mod reading;
mod rules;
mod saving;
mod search;
mod shaping;
mod side;
mod skill_tool;
mod subagents;
mod threads;

pub use account::{Account, Learned};
pub(crate) use firing::Seat;
pub use inner::Inner;
pub use part::Part;
pub use place::Place;
pub(crate) use place::{MAIN, placed, tool_ctx};
pub use reading::Begun;
pub use threads::Threads;

use crate::gate::Gate;
use crate::session::{Host, Parts};
use rules::Rules;
use runtime::{Outcome, run};
use sdk::settings::MAX_OUTPUT_TOKENS;
use sdk::spend::Spend;
use sdk::{Agent, Block, Ctx, Front, Message, Model, Refusal, Role, Settings};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};

pub fn ctx<'a>(host: &'a Host<'a>, settings: &'a Settings) -> Ctx<'a> {
    Ctx {
        settings,
        platform: &host.platform,
        http: host.http,
        clock: host.clock,
        random: host.random,
        browser: host.lent.browser,
        callback: host.lent.callback,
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

pub struct Engine<'a> {
    pub parts: &'a Parts<'a>,
    pub begun: Begun,
    pub host: &'a Host<'a>,
    pub own: Arc<Account>,
    pub others: Mutex<Vec<Arc<Account>>>,
    pub model_id: &'a str,
    pub models: &'a [Model],
    pub effort: &'a str,
    pub configuration: json::Value,
    pub conversation: &'a str,
    pub gate: &'a Mutex<Gate>,
    pub threads: &'a Mutex<Threads>,
    pub spend: &'a Mutex<Spend>,
    pub seen: Mutex<Vec<Message>>,
    pub trail: crate::trace::Trail,
    pub kept: AtomicUsize,
    pub activity: Mutex<Activity>,
    pub metadata: &'a Mutex<json::Value>,
    pub task: &'a Mutex<Option<String>>,
    pub woken: &'a Mutex<Vec<String>>,
    pub turn: u64,
}

impl Engine<'_> {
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
        self.with_job(agent, front, (part, who), place, |job, account| {
            let mut rules = Rules::new((self, account), front, main, agent, who, place);
            run(job, &account.config, messages, &mut rules)
        })?
    }

    fn output_limit(account: &Account, model: Option<&Model>) -> Result<u64, Refusal> {
        let declared = model
            .and_then(|found| found.capabilities.as_ref())
            .and_then(|caps| caps.max_output_tokens);
        let configured = || account.settings.get(MAX_OUTPUT_TOKENS).parse().ok();
        declared.or_else(configured).ok_or_else(|| {
            Refusal::from(format!(
                "the model declares no output limit; set {MAX_OUTPUT_TOKENS} under settings for {} in the settings file /status names",
                account.id()
            ))
        })
    }

    pub fn reply(&self, messages: &mut Vec<Message>) -> Result<Outcome, Refusal> {
        let main = self.parts.agents[0].as_ref();
        self.work(main, self.host.front, messages, Part::Main, "main")
    }
}
