use super::{answer, input};
use crate::link::{Link, field, text};
use crate::reach;
use json::Value;
use runtime::held;
use sdk::hook::{Agents, By, Event, Hook, HookCtx, HookResult, TurnRef};
use std::sync::Arc;
use wire::codec::{Fields, get};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Declared {
    pub(crate) id: Value,
    pub(crate) name: String,
    pub(crate) event: String,
    pub(crate) tools: Option<Vec<String>>,
    pub(crate) agents: Agents,
}

impl Declared {
    pub(crate) fn take(value: &Value) -> Result<Declared, String> {
        let agents = match value.get("agents").and_then(Value::as_str) {
            None | Some("all") => Agents::All,
            Some("main") => Agents::Main,
            Some("subagents") => Agents::Subagents,
            Some(other) => {
                return Err(format!(
                    "a hook's agents is `{other}`; use all, main or subagents"
                ));
            }
        };
        Ok(Declared {
            id: value.get("id").cloned().unwrap_or(Value::Null),
            name: get(value, "name")?,
            event: get(value, "event")?,
            tools: get(value, "tools")?,
            agents,
        })
    }
}

pub(crate) struct Remote {
    pub(crate) declared: Declared,
    pub(crate) link: Arc<Link>,
}

pub(crate) fn by(by: &By) -> Value {
    match by {
        By::Agent(thread) => Fields::new()
            .with("kind", &"agent".to_string())
            .with("thread", &thread.to_string()),
        By::Hook { hook, event } => Fields::new()
            .with("kind", &"hook".to_string())
            .with("hook", &hook.to_string())
            .with("event", &event.to_string()),
    }
    .done()
}

pub(crate) fn turned(turn: &TurnRef) -> Value {
    Fields::new()
        .with("number", &turn.number)
        .value("started_ms", Value::Number(turn.started_ms as f64))
        .with("calls", &turn.calls)
        .done()
}

pub(crate) fn context(ctx: &HookCtx) -> Value {
    let metadata = held(ctx.metadata).clone();
    let session = Fields::new()
        .with("id", &ctx.session.to_string())
        .value("metadata", metadata);
    let turn = turned(&ctx.turn);
    let agent = Fields::new()
        .with("thread", &ctx.thread.to_string())
        .with("main", &ctx.main);
    Fields::new()
        .value("session", session.done())
        .value("turn", turn)
        .value("agent", agent.done())
        .value("by", by(&ctx.by))
        .with("root", &ctx.root.to_string())
        .value("span", crate::link::span(ctx.span.trace, ctx.span.id))
        .done()
}

impl Hook for Remote {
    fn name(&self) -> &str {
        &self.declared.name
    }

    fn event(&self) -> &str {
        &self.declared.event
    }

    fn tools(&self) -> Option<Vec<&str>> {
        let tools = self.declared.tools.as_ref()?;
        Some(tools.iter().map(String::as_str).collect())
    }

    fn agents(&self) -> Agents {
        self.declared.agents
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let params = vec![
            field("hook", self.declared.id.clone()),
            field("event", text(event.name())),
            field("input", input::input(event)),
            field("ctx", context(ctx)),
        ];
        let serve = |method: &str, params: &Value| reach::core(ctx.core, method, params);
        let answered = self.link.call("hook.run", params, &serve)?;
        if let Some(metadata) = answered
            .get("metadata")
            .filter(|kept| kept.as_object().is_some())
        {
            *held(ctx.metadata) = metadata.clone();
            self.link.keep(metadata.clone());
        }
        answer::result(event.name(), &answered).map_err(|error| {
            format!(
                "the {} hook answered in a shape the engine does not read ({error}); answer a HookResult",
                self.declared.name
            )
        })
    }
}

pub(crate) fn declared_list(value: &Value) -> Result<Vec<Declared>, String> {
    match value {
        Value::Null => Ok(Vec::new()),
        Value::Array(items) => items.iter().map(Declared::take).collect(),
        _ => Err("hooks must be a list".to_string()),
    }
}
