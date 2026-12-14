use super::{World, field, parts, result};
use crate::Session;
use json::Value;
use json::schema::Schema;
use sdk::hook::Llm;
use sdk::{Block, Message, Role, Tool, ToolCtx};

struct Consult;

impl Tool for Consult {
    fn name(&self) -> &'static str {
        "consult"
    }

    fn description(&self) -> &'static str {
        "Consults"
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn main_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        let core = ctx.core.ok_or("no core")?;
        let seen = core.messages().len();
        let said = core.llm(Llm {
            label: "consult",
            system: Some("consulted"),
            messages: vec![Message {
                role: Role::User,
                blocks: vec![Block::Text("what now?".to_string())],
            }],
            ..Llm::default()
        })?;
        Ok(format!("{said} after {seen} messages"))
    }
}

#[test]
fn a_tool_reads_the_main_conversation_and_asks_a_model_without_tools() {
    let world = World::default();
    let host = world.host();
    let mut parts = parts();
    parts.tools.push(Box::new(Consult));
    let mut session = Session::open(parts, &host).unwrap();
    let key = [("key".to_string(), "sk-test".to_string())];
    session.connect("lines", &key).unwrap();
    session.set_model("lines:m1").unwrap();
    world.call("consult", "{}");
    world
        .bench
        .answer(200, &["{\"text\":\"check it\"}\n{\"done\":true}\n"]);
    world.done();
    session.send("plan it", None).unwrap();
    assert_eq!(
        result(&session, 2),
        ("check it after 2 messages".to_string(), false)
    );
    let asked = &world.bench.requests()[1];
    assert_eq!(field(asked, "tools"), "[]");
    assert_eq!(field(asked, "system"), "\"consulted\"");
}

#[test]
fn a_tool_only_for_the_main_agent_is_never_offered_to_another() {
    let world = World::default();
    let host = world.host();
    let mut parts = parts();
    parts.tools.push(Box::new(Consult));
    let mut session = Session::open(parts, &host).unwrap();
    let key = [("key".to_string(), "sk-test".to_string())];
    session.connect("lines", &key).unwrap();
    session.set_model("lines:m1").unwrap();
    world.call(
        "Agent",
        r#"{"description":"look","prompt":"look around","subagent_type":"twin"}"#,
    );
    world.done();
    world.done();
    session.send("go", None).unwrap();
    let requests = world.bench.requests();
    assert!(requests[0].contains("\"consult\""), "{}", requests[0]);
    assert!(!requests[1].contains("\"consult\""), "{}", requests[1]);
}
