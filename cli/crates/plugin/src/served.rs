use crate::codec::get;
use crate::hook::{Owned, put_result};
use crate::peer::{Answer, Asked, Fault, Peer};
use crate::reach::Reach;
use json::Value;
use sdk::hook::{By, Core, Event, Hook, HookCtx, HookResult, Llm, SpanRef, TurnRef};
use sdk::{Message, Tool, ToolCtx};
use std::sync::{Arc, Mutex};

struct Apart;

const APART: &str = "a plugin's hook does not reach the core; answer with context, show, block, confirm, allow or run";

impl Core for Apart {
    fn messages(&self) -> Vec<Message> {
        Vec::new()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, _request: Llm) -> Result<String, String> {
        Err(APART.to_string())
    }

    fn tool(&self, _name: &str, _args: &Value) -> Result<String, String> {
        Err(APART.to_string())
    }

    fn fire(&self, _event: &Event) -> HookResult {
        HookResult::default()
    }
}

fn text(params: &Value, name: &str) -> Result<String, Fault> {
    get(params, name).map_err(Fault::from)
}

fn ctx<'a>(reach: &'a Reach<'a>, root: &'a str, agent: &'a str) -> ToolCtx<'a> {
    ToolCtx {
        root,
        agent,
        files: reach,
        shell: reach,
        front: reach,
        http: &reach.lent,
        clock: &reach.lent,
        random: &reach.lent,
        vault: reach,
        core: None,
    }
}

pub fn tool(tools: &[Arc<dyn Tool>], peer: &Peer, asked: &Asked) -> Answer {
    let params = asked.params;
    let name = text(params, "tool")?;
    let tool = tools
        .iter()
        .find(|each| each.name() == name)
        .ok_or_else(|| Fault::from(format!("this plugin offers no tool named {name}")))?;
    let (root, agent) = (text(params, "root")?, text(params, "agent")?);
    let reach = Reach::new(peer, asked.id);
    let args = params.get("args").unwrap_or(&Value::Null);
    let said = tool.run(&ctx(&reach, &root, &agent), args)?;
    Ok(Value::String(said))
}

struct Context {
    session: String,
    root: String,
    thread: String,
    main: bool,
}

fn context(params: &Value) -> Result<Context, Fault> {
    let given = params.get("ctx").unwrap_or(&Value::Null);
    Ok(Context {
        session: text(given, "session")?,
        root: text(given, "root")?,
        thread: text(given, "thread")?,
        main: get(given, "main").map_err(Fault::from)?,
    })
}

pub fn hook(hooks: &[Arc<dyn Hook>], peer: &Peer, asked: &Asked) -> Answer {
    let params = asked.params;
    let name = text(params, "hook")?;
    let hook = hooks
        .iter()
        .find(|each| each.name() == name)
        .ok_or_else(|| Fault::from(format!("this plugin offers no hook named {name}")))?;
    let event = text(params, "event")?;
    let input = params.get("input").unwrap_or(&Value::Null);
    let owned = Owned::of(&event, input)?;
    let given = context(params)?;
    let reach = Reach::new(peer, asked.id);
    let tools = ctx(&reach, &given.root, &given.thread);
    let metadata = Mutex::new(Value::Null);
    let hooked = HookCtx {
        session: &given.session,
        metadata: &metadata,
        turn: TurnRef::default(),
        thread: &given.thread,
        main: given.main,
        by: By::Agent(&given.thread),
        root: &given.root,
        tools: &tools,
        core: &Apart,
        span: SpanRef::default(),
    };
    let result = owned.with(&reach, |event| hook.run(&hooked, event))?;
    Ok(put_result(&result)?)
}

#[cfg(test)]
mod tests;
