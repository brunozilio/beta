mod answer;
mod event;
mod work;

pub use answer::{put as put_result, take as take_result};
pub use event::{EVENTS, Owned, input};

use crate::codec::{Fields, get};
use crate::peer::Peer;
use json::Value;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use std::sync::Arc;

pub const RUN: &str = "hook.run";

#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    pub name: String,
    pub event: String,
    pub tools: Option<Vec<String>>,
    pub agents: Agents,
}

fn agents_name(agents: Agents) -> &'static str {
    match agents {
        Agents::All => "all",
        Agents::Main => "main",
        Agents::Subagents => "subagents",
    }
}

fn agents_of(value: &Value) -> Result<Agents, String> {
    match value.get("agents").and_then(Value::as_str) {
        None | Some("all") => Ok(Agents::All),
        Some("main") => Ok(Agents::Main),
        Some("subagents") => Ok(Agents::Subagents),
        Some(other) => Err(format!(
            "hooks: agents is `{other}`; use all, main or subagents"
        )),
    }
}

fn heard(event: &str) -> bool {
    EVENTS.contains(&event) || (!sdk::hook::BUILT_IN.contains(&event) && !event.trim().is_empty())
}

impl Declared {
    pub fn of(hook: &dyn Hook) -> Declared {
        Declared {
            name: hook.name().to_string(),
            event: hook.event().to_string(),
            tools: hook
                .tools()
                .map(|tools| tools.iter().map(|each| each.to_string()).collect()),
            agents: hook.agents(),
        }
    }

    pub fn put(&self) -> Value {
        Fields::new()
            .with("name", &self.name)
            .with("event", &self.event)
            .with("tools", &self.tools)
            .with("agents", &agents_name(self.agents).to_string())
            .done()
    }

    pub fn take(value: &Value) -> Result<Declared, String> {
        let name: String = get(value, "name")?;
        let event: String = get(value, "event")?;
        if name.trim().is_empty() {
            return Err("hooks: every hook needs a name".to_string());
        }
        if !heard(&event) {
            return Err(format!(
                "hooks: {name} listens to {event}, which a plugin cannot hear; use one of {} or an event of its own",
                EVENTS.join(", ")
            ));
        }
        Ok(Declared {
            tools: get(value, "tools")?,
            agents: agents_of(value)?,
            name,
            event,
        })
    }
}

pub fn taken(answer: &Value) -> Result<Vec<Declared>, String> {
    let Some(found) = answer.get("hooks") else {
        return Ok(Vec::new());
    };
    let listed = found.as_array().ok_or("hooks: expected a list")?;
    listed.iter().map(Declared::take).collect()
}

#[derive(Clone)]
pub struct Remote {
    peer: Arc<Peer>,
    declared: Arc<Declared>,
}

impl Remote {
    pub fn new(peer: Arc<Peer>, declared: Declared) -> Remote {
        Remote {
            peer,
            declared: Arc::new(declared),
        }
    }
}

fn context(ctx: &HookCtx) -> Value {
    Fields::new()
        .with("session", &ctx.session.to_string())
        .with("root", &ctx.root.to_string())
        .with("thread", &ctx.thread.to_string())
        .with("main", &ctx.main)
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
        let Some(input) = input(event) else {
            return Ok(HookResult::default());
        };
        let params = Fields::new()
            .with("hook", &self.declared.name)
            .with("event", &event.name().to_string())
            .value("input", input)
            .value("ctx", context(ctx))
            .done();
        let serve = |method: &str, params: &Value| crate::lend::answer(ctx.tools, method, params);
        let answer = self.peer.call(RUN, params, None, &serve)?;
        take_result(&answer).map_err(|error| {
            format!(
                "the plugin {} answered the hook {} wrongly: {error}",
                self.peer.name(),
                self.declared.name
            )
        })
    }
}

#[cfg(test)]
mod tests;
