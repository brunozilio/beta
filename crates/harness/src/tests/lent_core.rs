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
    crate::tests::keyed();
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
    crate::tests::keyed();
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

struct Tell;

impl Tool for Tell {
    fn name(&self) -> &'static str {
        "tell"
    }

    fn description(&self) -> &'static str {
        "Tells an agent"
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let core = ctx.core.ok_or("no core")?;
        let to = args.get("to").and_then(Value::as_str).unwrap_or_default();
        let listed: Vec<String> = core
            .threads()
            .iter()
            .map(|thread| format!("{} {} {}", thread.id, thread.agent, thread.label))
            .collect();
        let said = core.tell(to, "and the window?")?;
        Ok(format!(
            "{} | {} | {said}",
            core.session(),
            listed.join(",")
        ))
    }
}

#[test]
fn a_tool_carries_an_agent_thread_on_with_what_it_already_knows() {
    let world = World::default();
    let host = world.host();
    let mut parts = parts();
    parts.tools.push(Box::new(Tell));
    let mut session = Session::open(parts, &host).unwrap();
    crate::tests::keyed();
    session.set_model("lines:m1").unwrap();
    world.call(
        "Agent",
        r#"{"subagent_type":"scout","description":"Look","prompt":"find the door"}"#,
    );
    world
        .bench
        .answer(200, &["{\"text\":\"the door is red\"}\n{\"done\":true}\n"]);
    world.done();
    session.send("look", None).unwrap();
    world.call("tell", r#"{"to":"scout-1"}"#);
    world
        .bench
        .answer(200, &["{\"text\":\"blue\"}\n{\"done\":true}\n"]);
    world.done();
    session.send("more", None).unwrap();
    assert!(world.bench.requests()[4].contains("\"messages\":3"));
    let (said, failed) = result(&session, 6);
    let expected = format!(
        "{} | scout-1 scout Look | blue\n\n[agent scout-1:",
        session.id()
    );
    assert!(said.starts_with(&expected) && !failed, "{said}");
    session.clear();
    world.call("tell", r#"{"to":"scout-1"}"#);
    world.done();
    session.send("again", None).unwrap();
    let (said, failed) = result(&session, 2);
    assert!(failed && said.contains("ListAgents"), "{said}");
}
