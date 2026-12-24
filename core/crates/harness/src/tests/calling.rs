use super::hooked::{Log, nothing};
use super::{World, parts, result};
use crate::{Parts, Session};
use json::Value;
use json::schema::Schema;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use sdk::ports::Files;
use sdk::{Agent, Calls, Output, Tool, ToolCtx};
use std::sync::{Arc, Mutex};

struct Proxy;

impl Tool for Proxy {
    fn name(&self) -> &'static str {
        "proxy"
    }

    fn description(&self) -> &'static str {
        "Runs another tool through the core"
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let core = ctx.core.ok_or("no core")?;
        let tool = args.get("tool").and_then(Value::as_str).unwrap_or_default();
        let empty = Value::Object(Vec::new());
        let ran = core.tool(tool, args.get("args").unwrap_or(&empty));
        Ok(match ran {
            Ok(said) => format!("ran: {said}"),
            Err(problem) => format!("refused: {problem}"),
        })
    }
}

struct Reader {
    hooks: Vec<Box<dyn Hook>>,
}

impl Agent for Reader {
    fn name(&self) -> &str {
        "reader"
    }

    fn description(&self) -> &str {
        "Only reads"
    }

    fn instructions(&self) -> &str {
        "You only read."
    }

    fn tools(&self) -> Option<Vec<&str>> {
        Some(vec!["proxy", "look", "note"])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn hooks(&self) -> &[Box<dyn Hook>] {
        &self.hooks
    }
}

struct MainOnly(Arc<Mutex<Vec<String>>>);

impl Hook for MainOnly {
    fn name(&self) -> &str {
        "main-only"
    }

    fn event(&self) -> &str {
        "PreToolUse"
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::PreToolUse { attempt, .. } = event {
            runtime::held(&self.0).push(attempt.tool.to_string());
        }
        Ok(HookResult::default())
    }
}

fn proxied(hooks: Vec<Box<dyn Hook>>) -> Parts<'static> {
    let mut parts = parts();
    parts.tools.push(Box::new(Proxy));
    parts.agents.push(Box::new(Reader { hooks }));
    parts
}

fn opened<'a>(host: &'a crate::Host<'a>, parts: Parts<'a>) -> Session<'a> {
    let mut session = Session::open(parts, host).unwrap();
    crate::tests::keyed();
    session.set_model("lines:m1").unwrap();
    session
}

const HANDED: &str = r#"{"description":"read","prompt":"read it","subagent_type":"reader"}"#;

fn results(_: &HookCtx, event: &Event) -> Result<HookResult, String> {
    let Event::SubagentStop { messages, .. } = event else {
        return Ok(HookResult::default());
    };
    let blocks = messages.iter().flat_map(|message| &message.blocks);
    let said = blocks.filter_map(|block| match block {
        sdk::Block::ToolResult { content, .. } => Some(content.as_str()),
        _ => None,
    });
    Ok(HookResult {
        show: Some(said.collect::<Vec<&str>>().join("\n")),
        ..HookResult::default()
    })
}

#[test]
fn a_tool_call_a_read_only_agents_tool_makes_is_judged_as_that_agents_own() {
    let log = Log::default();
    let world = World::default();
    let host = world.host();
    let own = vec![log.hook("mine", "PreToolUse", nothing)];
    let mut parts = proxied(own);
    parts.hooks.push(log.hook("ended", "SubagentStop", results));
    let mut session = opened(&host, parts);
    world.call("Agent", HANDED);
    world.call("proxy", r#"{"tool":"note","args":{"path":"a.txt"}}"#);
    world.call(
        "proxy",
        r#"{"tool":"Agent","args":{"description":"x","prompt":"y","subagent_type":"scout"}}"#,
    );
    world.call("proxy", r#"{"tool":"look"}"#);
    world.done();
    world.done();
    session.send("hand it over", None).unwrap();
    assert!(!world.disk.exists("/work/a.txt"));
    assert_eq!(world.bench.requests().len(), 6);
    let shown = world.screen.notes().join("\n");
    assert!(shown.contains(crate::notes::READ_ONLY), "{shown}");
    assert!(
        shown.contains("refused: ") && shown.contains("Agent"),
        "{shown}"
    );
    assert!(shown.contains("ran: seen"), "{shown}");
    assert_eq!(
        log.seen(),
        vec![
            "mine:PreToolUseproxy",
            "mine:PreToolUsenote",
            "mine:PreToolUseproxy",
            "mine:PreToolUseproxy",
            "mine:PreToolUselook",
            "ended:SubagentStop",
        ]
    );
}

#[test]
fn a_tool_call_the_main_agents_tool_makes_reaches_the_hooks_kept_to_the_main_agent() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut parts = proxied(Vec::new());
    parts.hooks.push(Box::new(MainOnly(heard.clone())));
    let world = World::default();
    let host = world.host();
    let mut session = opened(&host, parts);
    world.call("proxy", r#"{"tool":"look"}"#);
    world.done();
    session.send("look through it", None).unwrap();
    assert_eq!(result(&session, 2), ("ran: seen".to_string(), false));
    assert_eq!(*runtime::held(&heard), vec!["proxy", "look"]);
}

struct Script;

impl Tool for Script {
    fn name(&self) -> &'static str {
        "script"
    }

    fn description(&self) -> &'static str {
        "Calls look"
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn calls_tools(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        Err("alone".to_string())
    }

    fn run_calling(
        &self,
        _ctx: &ToolCtx,
        _args: &Value,
        calls: &dyn Calls,
    ) -> Result<Output, String> {
        let asked = [("look".to_string(), Value::Object(Vec::new()))];
        calls.call(&asked).remove(0)
    }
}

fn past_shown(ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
    let Event::PostToolUse { past, .. } = event else {
        return Ok(HookResult::default());
    };
    Ok(HookResult {
        show: Some(format!("{} {} {}", past.tool, past.ok, ctx.main)),
        ..HookResult::default()
    })
}

#[test]
fn each_call_a_script_makes_reaches_post_tool_use_as_the_main_agents() {
    let mut parts = parts();
    parts.tools.push(Box::new(Script));
    parts
        .hooks
        .push(Log::default().hook("told", "PostToolUse", past_shown));
    let world = World::default();
    let host = world.host();
    let mut session = opened(&host, parts);
    world.call("script", "{}");
    world.done();
    session.send("look through it", None).unwrap();
    let notes = world.screen.notes().join("\n");
    let looked = notes.find("look true true");
    let ended = notes.find("script true true");
    assert!(looked.is_some() && looked < ended, "{notes}");
}
