use super::{World, parts};
use crate::Session;
use json::Value;
use json::schema::Schema;
use sdk::{Block, Tool, ToolCtx};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use testkit::PROMPTS;

struct Shift(Arc<OnceLock<Arc<AtomicUsize>>>);

impl Tool for Shift {
    fn name(&self) -> &'static str {
        "shift"
    }

    fn description(&self) -> &'static str {
        "Stands for the person moving the mode while the agent works"
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        if let Some(mode) = self.0.get() {
            mode.store(1, Ordering::SeqCst);
        }
        Ok("shifted".to_string())
    }
}

fn told(blocks: &[Block]) -> usize {
    format!("{blocks:?}").matches(PROMPTS.mode).count()
}

#[test]
fn a_mode_changed_during_a_turn_is_told_after_the_next_tool_call_and_only_once() {
    let world = World::default();
    let host = world.host();
    let held = Arc::new(OnceLock::new());
    let mut shifting = parts();
    shifting.tools.push(Box::new(Shift(Arc::clone(&held))));
    let mut session = Session::open(shifting, &host).unwrap();
    let key = [("key".to_string(), "sk-test".to_string())];
    session.connect("lines", &key).unwrap();
    session.set_model("lines:m1").unwrap();
    held.set(session.mode()).unwrap();
    world.call("shift", "{}");
    world.call("look", "{}");
    world.done();
    world.done();
    session.send("first", None).unwrap();
    let after = format!("{:?}", session.messages()[2].blocks);
    let note = format!("{} closed.\\n\\nOnly read.", PROMPTS.mode);
    assert!(after.contains(&note), "{after}");
    session.send("second", None).unwrap();
    let all: usize = session.messages().iter().map(|m| told(&m.blocks)).sum();
    assert_eq!(all, 1);
}

#[test]
fn a_mode_told_on_the_message_is_not_told_again_after_a_tool_call() {
    let world = World::default();
    let host = world.host();
    let mut session = super::ready(&host);
    session.mode().store(1, Ordering::SeqCst);
    world.call("look", "{}");
    world.done();
    session.send("first", None).unwrap();
    assert_eq!(told(&session.messages()[0].blocks), 1);
    let all: usize = session.messages().iter().map(|m| told(&m.blocks)).sum();
    assert_eq!(all, 1);
}
