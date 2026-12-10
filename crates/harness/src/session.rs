use crate::codec::string;
use crate::compact::{self, Plan};
use crate::engine::{Engine, Part, ctx, user};
use crate::hooks::When;
use crate::hooks::{self, Said};
use crate::log::{Log, Summary};
use crate::saved::Saved;
use crate::usage::{self, Measure, Usage};
use guardrails::Gate;
use runtime::Outcome;
use sdk::ports::{Browser, Callback, Clock, Files, Http, Random, Shell};
use sdk::{
    Agent, Block, Config, Ctx, Front, Guardrail, Info, Kind, Message, Mode, Model, Platform,
    Provider, Refusal, Refused, Role, Show, Skill, Tool,
};
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const PAGES: usize = 20;
const DEFAULT_EFFORT: &str = "medium";
const ASIDE: &str = "This is a side question. Answer it briefly from what you already know; you have no tools here and the answer is not kept in the conversation.";
const LIMIT_SHARE: u64 = 90;
const BUDGET_SHARE: u64 = 75;
const KEEP_DIVISOR: u64 = 4;
const FULL: &str = "The context window was nearly full; the older conversation was summarized.";
const OVERFLOWED: &str =
    "The context window filled up; the older conversation was summarized and the turn carried on.";
const NO_MODEL: &str = "no model is chosen yet; connect a provider and pick a model";
const SHELL_TIMEOUT_MS: u64 = 120_000;
const SHELL_MAX_CHARS: usize = 30_000;

pub struct Parts {
    pub providers: Vec<Box<dyn Provider>>,
    pub tools: Vec<Box<dyn Tool>>,
    pub agents: Vec<Box<dyn Agent>>,
    pub skills: Vec<Box<dyn Skill>>,
    pub modes: Vec<Box<dyn Mode>>,
}

impl Parts {
    pub(crate) fn helpers(&self) -> &[Box<dyn Agent>] {
        self.agents.get(1..).unwrap_or_default()
    }

    fn provider(&self, id: &str) -> Result<&dyn Provider, String> {
        let found = self.providers.iter().find(|each| each.info().id == id);
        found.map(|each| each.as_ref()).ok_or_else(|| {
            let known: Vec<&str> = self.providers.iter().map(|each| each.info().id).collect();
            format!(
                "there is no provider named {id}; use one of: {}",
                known.join(", ")
            )
        })
    }

    pub(crate) fn mode_at(&self, at: usize) -> &dyn Mode {
        self.modes[at % self.modes.len().max(1)].as_ref()
    }

    pub(crate) fn offered(&self, agent: &dyn Agent) -> Vec<&dyn Tool> {
        let wanted = |tool: &&dyn Tool| {
            agent
                .tools()
                .is_none_or(|names| names.contains(&tool.name()))
        };
        let own = self.tools.iter().map(|tool| tool.as_ref());
        own.filter(wanted).collect()
    }

    fn check(&self) -> Result<(), String> {
        if self.agents.is_empty() || self.modes.is_empty() {
            return Err("the harness needs at least one agent and one permission mode".to_string());
        }
        Ok(())
    }
}

pub struct Host<'a> {
    pub files: &'a dyn Files,
    pub shell: &'a dyn Shell,
    pub front: &'a dyn Front,
    pub http: &'a dyn Http,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub browser: &'a dyn Browser,
    pub callback: &'a dyn Callback,
    pub platform: Platform,
    pub root: String,
    pub home: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub info: Info,
    pub connected: bool,
}

pub struct Session<'a> {
    parts: Parts,
    host: &'a Host<'a>,
    saved: Saved,
    gate: RefCell<Gate>,
    mode: Arc<AtomicUsize>,
    messages: Vec<Message>,
    models: Vec<Model>,
    id: String,
    used: u64,
    ran: Vec<String>,
}

fn effort_of(saved: &Saved) -> &str {
    if saved.effort.is_empty() {
        DEFAULT_EFFORT
    } else {
        &saved.effort
    }
}

fn split(model: &str) -> Result<(&str, &str), String> {
    model.split_once(':').ok_or_else(|| NO_MODEL.to_string())
}

struct Unlisted {
    renewable: bool,
    message: String,
}

impl From<String> for Unlisted {
    fn from(message: String) -> Self {
        Unlisted {
            renewable: false,
            message,
        }
    }
}

fn catalog(
    provider: &dyn Provider,
    host: &Host,
    saved: &Saved,
    config: &mut Config,
) -> Result<Vec<Model>, String> {
    let settings = saved.settings(provider.info().id, provider.settings());
    let ctx = ctx(host, &settings);
    let unlisted = match pages(provider, host, &ctx, config) {
        Ok(models) => return Ok(models),
        Err(unlisted) => unlisted,
    };
    let previous = match (&config.auth, unlisted.renewable) {
        (Some(previous), true) => previous,
        _ => return Err(unlisted.message),
    };
    let tokens = runtime::renewed(provider, &ctx, previous).map_err(|error| {
        format!("the sign-in expired and could not be renewed ({error}); sign in again")
    })?;
    config.auth = Some(tokens);
    pages(provider, host, &ctx, config).map_err(|unlisted| unlisted.message)
}

fn pages(
    provider: &dyn Provider,
    host: &Host,
    ctx: &Ctx,
    config: &Config,
) -> Result<Vec<Model>, Unlisted> {
    let id = provider.info().id;
    let mut models = Vec::new();
    let mut after = String::new();
    for _ in 0..PAGES {
        let Some(call) = provider.catalog(ctx, config, &after) else {
            break;
        };
        let reply = match &call.body {
            Some(body) => host.http.post(&call.url, &call.headers, body)?,
            None => host.http.get(&call.url, &call.headers)?,
        };
        if reply.status >= 400 {
            return Err(refused(provider, reply.status, &reply.body));
        }
        let value = json::parse(&reply.body)
            .map_err(|_| format!("{id} answered the model list with something that is not JSON"))?;
        let page = provider.page(ctx, config, &value)?;
        models.extend(page.models);
        match page.next {
            Some(next) if !next.is_empty() => after = next,
            _ => break,
        }
    }
    Ok(provider.finish(ctx, config, models))
}

fn refused(provider: &dyn Provider, status: u16, body: &str) -> Unlisted {
    let refusal = provider.classify(&Refused {
        status,
        headers: &[],
        body,
    });
    let retries = provider
        .session()
        .is_some_and(|session| session.retries_after_refresh(status));
    Unlisted {
        renewable: retries || refusal.kind == Kind::Unauthorized,
        message: refusal.message,
    }
}

fn clip(text: &str) -> String {
    if text.chars().count() <= SHELL_MAX_CHARS {
        return text.to_string();
    }
    let kept: String = text.chars().take(SHELL_MAX_CHARS).collect();
    format!("{kept}\n... output cut at {SHELL_MAX_CHARS} characters")
}

impl<'a> Session<'a> {
    pub fn open(
        parts: Parts,
        guardrails: Vec<Box<dyn Guardrail>>,
        host: &'a Host<'a>,
    ) -> Result<Self, String> {
        parts.check()?;
        let saved = Saved::load(host.files, &format!("{}/config.json", host.home))?;
        let mut session = Session {
            parts,
            host,
            saved,
            gate: RefCell::new(Gate::new(guardrails)),
            mode: Arc::new(AtomicUsize::new(0)),
            messages: Vec::new(),
            models: Vec::new(),
            id: String::new(),
            used: 0,
            ran: Vec::new(),
        };
        session.clear();
        Ok(session)
    }

    fn save(&self) -> Result<(), String> {
        self.saved
            .save(self.host.files, &format!("{}/config.json", self.host.home))
    }

    fn log(&self) -> Log<'a> {
        Log {
            files: self.host.files,
            folder: format!("{}/sessions", self.host.home),
        }
    }

    pub fn clear(&mut self) {
        let host = self.host;
        self.id = format!(
            "{:013}-{}",
            host.clock.now_ms().max(0),
            host.random.token(6)
        );
        self.messages.clear();
        self.used = 0;
        self.ran.clear();
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn used(&self) -> u64 {
        self.used
    }

    pub fn window(&self) -> u64 {
        let Ok((provider, _)) = split(&self.saved.model) else {
            return 0;
        };
        let known = self
            .models
            .iter()
            .find(|model| model.id == self.saved.model);
        let listed = known.and_then(|model| model.window);
        listed.unwrap_or_else(|| {
            self.parts
                .provider(provider)
                .map_or(0, |found| found.info().window)
        })
    }

    pub fn usage(&self) -> Usage {
        let window = self.window();
        usage::measure(&Measure {
            parts: &self.parts,
            mode: self.mode.load(Ordering::SeqCst),
            root: &self.host.root,
            messages: &self.messages,
            reported: self.used,
            window,
            limit: self.room().limit.min(window),
        })
    }

    pub fn sessions(&self) -> Vec<Summary> {
        self.log().list()
    }

    pub fn resume(&mut self, id: &str) -> Result<(), String> {
        self.messages = self.log().load(id)?;
        self.id = id.to_string();
        self.used = 0;
        Ok(())
    }

    pub fn mode(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.mode)
    }

    pub fn modes(&self) -> Vec<(&'static str, &'static str)> {
        self.parts
            .modes
            .iter()
            .map(|mode| (mode.name(), mode.footer()))
            .collect()
    }

    pub fn skills(&self) -> Vec<(&'static str, &'static str)> {
        self.parts
            .skills
            .iter()
            .map(|skill| (skill.name(), skill.description()))
            .collect()
    }

    pub fn skill(&self, name: &str) -> Option<&'static str> {
        let found = self.parts.skills.iter().find(|skill| skill.name() == name);
        found.map(|skill| skill.instructions())
    }

    pub fn model(&self) -> &str {
        &self.saved.model
    }

    pub fn effort(&self) -> &str {
        effort_of(&self.saved)
    }

    pub fn set_effort(&mut self, effort: &str) -> Result<(), String> {
        self.saved.effort = effort.to_string();
        self.save()
    }

    pub fn set_model(&mut self, model: &str) -> Result<(), String> {
        let (provider, _) = split(model)
            .map_err(|_| format!("`{model}` is not a model id; they look like provider:model"))?;
        self.parts.provider(provider)?;
        if self.saved.config(provider).is_none() {
            return Err(format!("{provider} is not connected yet; connect it first"));
        }
        self.saved.model = model.to_string();
        self.save()
    }

    pub fn providers(&self) -> Vec<Listed> {
        let listed = |provider: &dyn Provider| {
            let info = provider.info();
            let config = self.saved.config(info.id);
            let connected = config.is_some_and(|config| provider.check(config).is_ok());
            Listed { info, connected }
        };
        let all = self.parts.providers.iter();
        all.map(|provider| listed(provider.as_ref())).collect()
    }

    pub fn connect(&mut self, id: &str, fields: &[(String, String)]) -> Result<(), String> {
        let provider = self.parts.provider(id)?;
        let settings = self.saved.settings(id, provider.settings());
        let ctx = ctx(self.host, &settings);
        let key = fields.iter().find(|(name, _)| name == "key");
        let key = key.map_or("", |(_, value)| value.trim());
        let config = if key.is_empty() {
            provider.sign_in(&ctx)?
        } else {
            Config {
                api_key: key.to_string(),
                ..Config::default()
            }
        };
        provider.check(&config)?;
        self.saved.connect(id, config);
        self.models.retain(|model| model.provider != id);
        self.save()
    }

    pub fn disconnect(&mut self, id: &str) -> Result<(), String> {
        self.saved.disconnect(id);
        self.models.retain(|model| model.provider != id);
        if self.saved.model.starts_with(&format!("{id}:")) {
            self.saved.model.clear();
        }
        self.save()
    }

    pub fn models(&mut self) -> (Vec<Model>, Vec<(String, String)>) {
        let mut problems = Vec::new();
        let ids: Vec<String> = self
            .saved
            .providers
            .iter()
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            let listed = self.models.iter().any(|model| model.provider == id);
            if listed || self.parts.provider(&id).is_err() {
                continue;
            }
            let Some(mut config) = self.saved.config(&id).cloned() else {
                continue;
            };
            match self.listed(&id, &mut config) {
                Ok(models) => self.models.extend(models),
                Err(error) => problems.push((id, error)),
            }
        }
        (self.models.clone(), problems)
    }

    fn listed(&mut self, id: &str, config: &mut Config) -> Result<Vec<Model>, String> {
        let provider = self.parts.provider(id)?;
        let before = config.clone();
        let found = catalog(provider, self.host, &self.saved, config);
        if *config != before {
            self.saved.connect(id, config.clone());
            self.save()?;
        }
        found
    }

    fn learn(&mut self, id: &str, config: &mut Config) {
        if self.models.iter().any(|model| model.provider == id) {
            return;
        }
        if let Ok(models) = self.listed(id, config) {
            self.models.extend(models);
        }
    }

    pub fn send(&mut self, text: &str, extra: Option<&str>) -> Result<Outcome, Refusal> {
        self.exchange(text, extra, Part::Main)
    }

    pub fn aside(&mut self, question: &str) -> Result<Outcome, Refusal> {
        self.exchange(question, Some(ASIDE), Part::Aside)
    }

    pub fn shell(&mut self, command: &str) -> Result<String, String> {
        let command = command.trim();
        if command.is_empty() {
            return Err("type a command after !, for example !git status".to_string());
        }
        let output = self
            .host
            .shell
            .run(command, &self.host.root, SHELL_TIMEOUT_MS)?;
        let status = (output.status != 0).then(|| format!("(exit {})", output.status));
        let shown = [Some(output.text.trim_end().to_string()), status]
            .into_iter()
            .flatten()
            .filter(|piece| !piece.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        self.ran.push(format!(
            "The user ran a shell command in the project root.\n<bash-input>{command}</bash-input>\n<bash-output>{}</bash-output>",
            clip(&shown)
        ));
        Ok(shown)
    }

    pub fn rewind(&mut self) -> Result<Option<String>, String> {
        let asked = |message: &Message| match message.blocks.first() {
            Some(Block::Text(text)) if message.role == Role::User => Some(text.clone()),
            _ => None,
        };
        let found = self.messages.iter().enumerate().rev();
        let Some((at, text)) = found
            .filter_map(|(at, message)| Some((at, asked(message)?)))
            .next()
        else {
            return Ok(None);
        };
        self.messages.truncate(at);
        self.log().rewrite(&self.id, &self.messages)?;
        Ok(Some(text))
    }

    pub fn connectors(&self) -> &[json::Value] {
        self.saved.connectors()
    }

    pub fn set_connectors(&mut self, connectors: Vec<json::Value>) -> Result<(), String> {
        self.saved.set_connectors(connectors);
        self.save()
    }

    pub fn config_path(&self) -> String {
        format!("{}/config.json", self.host.home)
    }

    pub fn compact(&mut self, focus: &str) -> Result<bool, Refusal> {
        let plan = Plan {
            keep: 0,
            budget: self.budget(),
            focus: Some(focus),
        };
        let mut messages = std::mem::take(&mut self.messages);
        let done = self.with_engine(|engine| shrunk(engine, &mut messages, &plan));
        self.messages = messages;
        let compacted = done??;
        if compacted {
            self.log().rewrite(&self.id, &self.messages)?;
            self.used = compact::estimate(&self.messages);
        }
        Ok(compacted)
    }

    fn budget(&self) -> u64 {
        self.window() * BUDGET_SHARE / 100
    }

    fn room(&self) -> Room {
        let window = self.window();
        let chosen = self
            .models
            .iter()
            .find(|model| model.id == self.saved.model);
        let given = chosen
            .and_then(|model| model.capabilities.as_ref())
            .and_then(|caps| caps.auto_compact_token_limit);
        let limit = match window {
            0 => u64::MAX,
            _ => given.unwrap_or(window * LIMIT_SHARE / 100),
        };
        Room {
            used: self.used,
            limit,
            keep: window / KEEP_DIVISOR,
            budget: self.budget(),
        }
    }

    fn with_engine<T>(&mut self, work: impl FnOnce(&Engine) -> T) -> Result<T, Refusal> {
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
            effort: effort_of(&self.saved),
            conversation: &self.id,
            hooks: &self.saved.hooks,
            gate: &self.gate,
            mode: &self.mode,
            config: RefCell::new(config.clone()),
        };
        let done = work(&engine);
        let renewed = engine.config.into_inner();
        if renewed != config {
            self.saved.connect(id, renewed);
            self.save()?;
        }
        Ok(done)
    }

    fn exchange(
        &mut self,
        text: &str,
        extra: Option<&str>,
        part: Part,
    ) -> Result<Outcome, Refusal> {
        let mut blocks = vec![Block::Text(text.to_string())];
        blocks.extend(extra.map(|extra| Block::Reminder(extra.to_string())));
        if part == Part::Aside {
            let mut side = self.messages.clone();
            side.push(user(blocks));
            return self.with_engine(|engine| engine.reply(&mut side, part))?;
        }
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

struct Room {
    used: u64,
    limit: u64,
    keep: u64,
    budget: u64,
}

struct Turned {
    result: Result<Outcome, Refusal>,
    compacted: bool,
}

fn shrunk(engine: &Engine, messages: &mut Vec<Message>, plan: &Plan) -> Result<bool, Refusal> {
    compact::shrink(messages, plan, &mut |prompt| engine.summarize(prompt))
}

fn fitted(engine: &Engine, messages: &mut Vec<Message>, room: &Room, note: &str) -> bool {
    let plan = Plan {
        keep: room.keep,
        budget: room.budget,
        focus: None,
    };
    let front = engine.host.front;
    match shrunk(engine, messages, &plan) {
        Ok(true) => {
            front.show(&Show::Note(note));
            true
        }
        Ok(false) => false,
        Err(refusal) => {
            front.show(&Show::Note(&format!("Compaction skipped: {refusal}")));
            false
        }
    }
}

fn converse(
    engine: &Engine,
    messages: &mut Vec<Message>,
    blocks: Vec<Block>,
    ran: &mut Vec<String>,
    room: &Room,
) -> Result<Turned, Refusal> {
    engine.gate.borrow_mut().begin();
    let text = match blocks.first() {
        Some(Block::Text(text)) => text.clone(),
        _ => String::new(),
    };
    let mut blocks = blocks;
    match hooks::run(engine, When::Prompt, None, vec![("prompt", string(&text))]) {
        Said::Blocked(reason) => return Err(Refusal::from(reason)),
        Said::Context(context) => blocks.push(Block::Reminder(context)),
        Said::Quiet => {}
    }
    blocks.extend(ran.drain(..).map(Block::Reminder));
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
