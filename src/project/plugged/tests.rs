use super::{hooks, tools};
use crate::project::Brought;
use json::Value;
use json::schema::Schema;
use sdk::hook::{Agents, Event, HookCtx, HookResult};
use sdk::{Hook, Tool, ToolCtx};
use std::sync::Arc;
use testkit::Rig;

struct Echo;

impl Tool for Echo {
    fn name(&self) -> &'static str {
        "Echo"
    }

    fn description(&self) -> &'static str {
        "Says back what it is given"
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn skill(&self) -> Option<&'static str> {
        Some("init")
    }

    fn run(&self, _ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        Ok(args.to_json())
    }
}

struct Watch;

impl Hook for Watch {
    fn name(&self) -> &str {
        "watch"
    }

    fn event(&self) -> &str {
        "PreToolUse"
    }

    fn tools(&self) -> Option<Vec<&str>> {
        Some(vec!["Edit"])
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, _ctx: &HookCtx, _event: &Event) -> Result<HookResult, String> {
        Ok(HookResult::block("held"))
    }
}

#[test]
fn a_plugin_s_tools_join_each_session_as_they_were_offered() {
    let brought = Brought {
        tools: vec![Arc::new(Echo)],
        ..Brought::default()
    };
    let joined = tools(&brought);
    let rig = Rig::new();
    assert_eq!(joined[0].name(), "Echo");
    assert_eq!(joined[0].skill(), Some("init"));
    assert!(joined[0].read_only());
    assert_eq!(
        joined[0].run(&rig.ctx(), &Value::Bool(true)).unwrap(),
        "true"
    );
}

#[test]
fn a_plugin_s_hooks_join_each_session_listening_where_they_said() {
    let brought = Brought {
        hooks: vec![Arc::new(Watch)],
        ..Brought::default()
    };
    let joined = hooks(&brought);
    assert_eq!(joined[0].name(), "watch");
    assert_eq!(joined[0].event(), "PreToolUse");
    assert_eq!(joined[0].tools(), Some(vec!["Edit"]));
    assert_eq!(joined[0].agents(), Agents::Main);
}
