use crate::codec::{object, string};
use crate::hooks::{Action, Hook, When};
use crate::session::{Host, Parts};
use guardrails::Gate;
use json::Value;
use json::schema::{Schema, required};
use runtime::{Control, Job, Link, Outcome, ask, run};
use sdk::front::Request;
use sdk::tool::text;
use sdk::{
    Agent, Answer, Attempt, Block, Cache, Config, Ctx, Decision, Front, Intent, Message, Mode,
    Model, Past, Provider, Question, Refusal, Role, Settings, Show, Tool, ToolCtx, Turn,
};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

const HOOK_TIMEOUT_MS: u64 = 60_000;
const MAX_TOKENS: u64 = 32_000;
const BLOCK: &str = "BLOCK";
const BRIEF: usize = 60;
const READ_ONLY: &str = "this agent only reads; report what should change instead of changing it";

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

pub enum Said {
    Quiet,
    Context(String),
    Blocked(String),
}

pub struct Engine<'a> {
    pub parts: &'a Parts,
    pub host: &'a Host<'a>,
    pub provider: &'a dyn Provider,
    pub settings: Settings,
    pub model: Option<&'a Model>,
    pub model_id: &'a str,
    pub effort: &'a str,
    pub conversation: &'a str,
    pub hooks: &'a [Hook],
    pub gate: &'a RefCell<Gate>,
    pub mode: &'a AtomicUsize,
    pub config: RefCell<Config>,
}

impl Engine<'_> {
    fn mode(&self) -> &dyn Mode {
        let modes = &self.parts.modes;
        let at = self.mode.load(Ordering::SeqCst) % modes.len().max(1);
        modes[at].as_ref()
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
        let tool_ctx = ToolCtx {
            root: &host.root,
            files: host.files,
            shell: host.shell,
            front,
            http: host.http,
            clock: host.clock,
            random: host.random,
        };
        let (helper, skill) = (AgentTool { engine: self }, SkillTool { parts: self.parts });
        let wanted = |tool: &&dyn Tool| {
            agent
                .tools()
                .is_none_or(|names| names.contains(&tool.name()))
        };
        let own = self.parts.tools.iter().map(|tool| tool.as_ref());
        let mut tools: Vec<&dyn Tool> = own.filter(wanted).collect();
        if part == Part::Aside {
            tools.clear();
        }
        let helpers: &[Box<dyn Agent>] = if main { self.parts.helpers() } else { &[] };
        if !helpers.is_empty() {
            tools.push(&helper);
        }
        if !self.parts.skills.is_empty() && part != Part::Aside {
            tools.push(&skill);
        }
        let system =
            crate::prompt::system(agent, self.mode(), &host.root, helpers, &self.parts.skills);
        let job = Job {
            link: Link {
                provider: self.provider,
                ctx: &ctx,
                model: self.model,
            },
            model: self.model_id,
            system: &system,
            effort: self.effort,
            max_tokens: MAX_TOKENS,
            conversation: self.conversation,
            cache: part.cache(),
            tools: &tools,
            ctx: &tool_ctx,
        };
        let mut rules = Rules {
            engine: self,
            main,
            read_only: agent.read_only(),
            stopped: false,
        };
        run(&job, &self.config, messages, &mut rules)
    }

    pub fn reply(&self, messages: &mut Vec<Message>, part: Part) -> Result<Outcome, Refusal> {
        let main = self.parts.agents[0].as_ref();
        self.work(main, self.host.front, messages, part)
    }

    pub fn summarize(&self, prompt: &str) -> Result<String, Refusal> {
        let ctx = ctx(self.host, &self.settings);
        let link = Link {
            provider: self.provider,
            ctx: &ctx,
            model: self.model,
        };
        let turn = Turn {
            model: self.model_id.to_string(),
            system: crate::compact::SUMMARIZER.to_string(),
            messages: vec![user(vec![Block::Text(prompt.to_string())])],
            tools: Vec::new(),
            effort: self.effort.to_string(),
            max_tokens: MAX_TOKENS,
            intent: Some(Intent {
                cache: Some(Cache::None),
                key: None,
            }),
            conversation: String::new(),
        };
        let quiet = Inner::new(self.host.front, "compact");
        let reply = ask(&link, &self.config, &turn, &quiet)?;
        let texts = reply.blocks.iter().filter_map(|block| match block {
            Block::Text(text) => Some(text.as_str()),
            _ => None,
        });
        Ok(texts.collect::<Vec<_>>().join("\n"))
    }

    pub fn hooks(&self, when: When, tool: Option<&str>, fields: Vec<(&str, Value)>) -> Said {
        if !self.hooks.iter().any(|hook| hook.matches(when, tool)) {
            return Said::Quiet;
        }
        let mut event = vec![("event", string(when.name()))];
        event.extend(fields);
        let about = &object(event).to_json();
        let mut context = Vec::new();
        for hook in self.hooks.iter().filter(|hook| hook.matches(when, tool)) {
            match self.hook(hook, about) {
                Said::Blocked(reason) => return Said::Blocked(reason),
                Said::Context(text) => context.push(text),
                Said::Quiet => {}
            }
        }
        if context.is_empty() {
            Said::Quiet
        } else {
            Said::Context(context.join("\n\n"))
        }
    }

    fn hook(&self, hook: &Hook, about: &str) -> Said {
        match &hook.action {
            Action::Command(command) => self.command(command, about),
            Action::Agent { name, prompt } => self.checker(name, prompt, about),
        }
    }

    fn command(&self, command: &str, about: &str) -> Said {
        let host = self.host;
        let path = format!("{}/hook-event.json", host.home);
        if let Err(error) = host.files.write(&path, about) {
            return Said::Blocked(format!("the hook `{command}` could not run: {error}"));
        }
        let line = format!(
            "BETA_HOOK_EVENT='{}' {command}",
            path.replace('\'', "'\\''")
        );
        match host.shell.run(&line, &host.root, HOOK_TIMEOUT_MS) {
            Err(error) => Said::Blocked(format!("the hook `{command}` could not run: {error}")),
            Ok(output) if output.status != 0 && output.text.trim().is_empty() => Said::Blocked(
                format!("the hook `{command}` failed with status {}", output.status),
            ),
            Ok(output) if output.status != 0 => Said::Blocked(output.text.trim().to_string()),
            Ok(output) if output.text.trim().is_empty() => Said::Quiet,
            Ok(output) => Said::Context(output.text.trim().to_string()),
        }
    }

    fn checker(&self, name: &str, prompt: &str, about: &str) -> Said {
        let front = self.host.front;
        let Some(agent) = self.parts.agents.iter().find(|agent| agent.name() == name) else {
            return Said::Blocked(format!(
                "a hook names the agent `{name}`, which does not exist; fix the hooks in the configuration"
            ));
        };
        let quiet = Inner::new(front, name);
        let mut messages = vec![user(vec![Block::Text(format!("{prompt}\n\n{about}"))])];
        match self.work(agent.as_ref(), &quiet, &mut messages, Part::Helper) {
            Err(refusal) => {
                front.show(&Show::Note(&format!(
                    "The hook agent {name} failed: {refusal}"
                )));
                Said::Quiet
            }
            Ok(outcome) => match outcome.text.trim().strip_prefix(BLOCK) {
                Some(reason) => Said::Blocked(reason.trim_start_matches(':').trim().to_string()),
                None if outcome.text.trim().is_empty() => Said::Quiet,
                None => Said::Context(outcome.text.trim().to_string()),
            },
        }
    }
}

struct Rules<'a> {
    engine: &'a Engine<'a>,
    main: bool,
    read_only: bool,
    stopped: bool,
}

impl Control for Rules<'_> {
    fn judge(&mut self, attempt: &Attempt) -> Decision {
        if self.read_only && !attempt.read_only {
            return Decision::Deny(READ_ONLY.to_string());
        }
        let engine = self.engine;
        let decision = engine.gate.borrow().judge(engine.mode(), attempt);
        if !self.main || matches!(decision, Decision::Deny(_)) {
            return decision;
        }
        let fields = vec![
            ("tool", string(attempt.tool)),
            ("args", attempt.args.clone()),
        ];
        match engine.hooks(When::BeforeTool, Some(attempt.tool), fields) {
            Said::Blocked(reason) => Decision::Deny(reason),
            Said::Context(_) | Said::Quiet => decision,
        }
    }

    fn always(&mut self, tool: &str) {
        self.engine.gate.borrow_mut().always(tool);
    }

    fn after(&mut self, past: Past, text: &str) -> Option<String> {
        let args = json::parse(&past.args).unwrap_or(Value::Null);
        let fields = vec![
            ("tool", string(&past.tool)),
            ("args", args),
            ("ok", Value::Bool(past.ok)),
            ("result", string(text)),
        ];
        let tool = past.tool.clone();
        self.engine.gate.borrow_mut().record(past);
        if !self.main {
            return None;
        }
        match self.engine.hooks(When::AfterTool, Some(&tool), fields) {
            Said::Blocked(said) | Said::Context(said) => Some(said),
            Said::Quiet => None,
        }
    }

    fn stopping(&mut self, text: &str) -> Option<String> {
        if !self.main || self.stopped {
            return None;
        }
        match self
            .engine
            .hooks(When::Stop, None, vec![("answer", string(text))])
        {
            Said::Blocked(reason) => {
                self.stopped = true;
                Some(reason)
            }
            Said::Context(_) | Said::Quiet => None,
        }
    }
}

struct Inner<'a> {
    outer: &'a dyn Front,
    label: &'a str,
    tokens: AtomicU64,
}

impl<'a> Inner<'a> {
    fn new(outer: &'a dyn Front, label: &'a str) -> Self {
        Inner {
            outer,
            label,
            tokens: AtomicU64::new(0),
        }
    }
}

fn brief(args: &Value) -> String {
    let fields = args.as_object().unwrap_or_default();
    let first = fields
        .iter()
        .find_map(|(_, value)| value.as_str())
        .unwrap_or_default();
    first
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(BRIEF)
        .collect()
}

impl Front for Inner<'_> {
    fn show(&self, event: &Show) {
        match event {
            Show::Call { name, args, .. } => self.outer.show(&Show::AgentStep {
                label: self.label,
                step: format!("{name} {}", brief(args)).trim(),
                tokens: self.tokens.swap(0, Ordering::SeqCst),
            }),
            Show::Usage { output, .. } => {
                self.tokens.fetch_add(*output, Ordering::SeqCst);
            }
            _ => {}
        }
    }

    fn approve(&self, request: &Request) -> Answer {
        self.outer.approve(request)
    }

    fn ask(&self, question: &Question) -> Option<Vec<String>> {
        self.outer.ask(question)
    }

    fn cancelled(&self) -> bool {
        self.outer.cancelled()
    }
}

struct AgentTool<'a> {
    engine: &'a Engine<'a>,
}

impl Tool for AgentTool<'_> {
    fn name(&self) -> &'static str {
        "agent"
    }

    fn description(&self) -> &'static str {
        "Hands a task to another agent, which works on its own and reports back. \
         It starts with no memory of this conversation, so the prompt must carry everything it needs."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "agent",
                Schema::String,
                "The name of the agent, from the list in the instructions",
            ),
            required(
                "label",
                Schema::String,
                "Three to five words shown on screen while it works",
            ),
            required(
                "prompt",
                Schema::String,
                "The whole task, with what is already known",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let (name, label) = (text(args, "agent")?, text(args, "label")?);
        let helpers = self.engine.parts.helpers();
        let agent = helpers
            .iter()
            .find(|agent| agent.name() == name)
            .ok_or_else(|| {
                let known: Vec<&str> = helpers.iter().map(|agent| agent.name()).collect();
                format!(
                    "there is no agent named {name}; use one of: {}",
                    known.join(", ")
                )
            })?;
        ctx.front.show(&Show::AgentStart {
            agent: name,
            label,
            args,
        });
        let quiet = Inner::new(ctx.front, label);
        let mut messages = vec![user(vec![Block::Text(text(args, "prompt")?.to_string())])];
        let done = self
            .engine
            .work(agent.as_ref(), &quiet, &mut messages, Part::Helper);
        let done = done
            .map(|outcome| outcome.text)
            .map_err(|refusal| refusal.message);
        let (ok, said) = match &done {
            Ok(said) => (true, said.as_str()),
            Err(said) => (false, said.as_str()),
        };
        ctx.front.show(&Show::AgentDone { ok, text: said });
        done
    }
}

struct SkillTool<'a> {
    parts: &'a Parts,
}

impl Tool for SkillTool<'_> {
    fn name(&self) -> &'static str {
        "skill"
    }

    fn description(&self) -> &'static str {
        "Loads the instructions of a skill listed in the instructions. Follow them for the task at hand."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required(
            "name",
            Schema::String,
            "The name of the skill",
        )])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let name = text(args, "name")?;
        let skills = &self.parts.skills;
        let found = skills.iter().find(|skill| skill.name() == name);
        found
            .map(|skill| skill.instructions().to_string())
            .ok_or_else(|| {
                let known: Vec<&str> = skills.iter().map(|skill| skill.name()).collect();
                format!(
                    "there is no skill named {name}; use one of: {}",
                    known.join(", ")
                )
            })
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
