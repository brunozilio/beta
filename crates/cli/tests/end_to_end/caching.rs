use super::{World, with_app};
use ::commands::handle;
use json::Value;
use sdk::ports::Files;
use sdk::{Block, Role, Turn};
use std::sync::atomic::Ordering;

const PLAN: usize = 2;

fn two_turns(world: &World) -> (Turn, Turn) {
    world
        .disk
        .write("/work/AGENTS.md", "Run the tests first.")
        .unwrap();
    with_app(world, 0, true, |app| {
        handle(app, "hello").unwrap();
        app.session.mode().store(PLAN, Ordering::SeqCst);
        handle(app, "/advisor on").unwrap();
        world
            .disk
            .write("/work/AGENTS.md", "Run the tests last.")
            .unwrap();
        handle(app, "and now?").unwrap();
    });
    let tape = world.tape.lock().unwrap();
    let mut main = tape.iter().filter(|turn| !turn.tools.is_empty()).cloned();
    (main.next().unwrap(), main.next().unwrap())
}

fn aside_call(world: &World) -> (Turn, Turn) {
    with_app(world, 0, true, |app| {
        handle(app, "hello").unwrap();
        handle(app, "/btw what is this?").unwrap();
    });
    let tape = world.tape.lock().unwrap();
    let mut offered = tape.iter().filter(|turn| !turn.tools.is_empty()).cloned();
    let main = offered.next().unwrap();
    let aside = offered.next().unwrap();
    assert!(offered.next().is_none());
    (main, aside)
}

fn compaction_call(world: &World) -> (Turn, Turn) {
    with_app(world, 0, true, |app| {
        handle(app, "hello").unwrap();
        handle(app, "and now?").unwrap();
        handle(app, "/compact").unwrap();
    });
    let tape = world.tape.lock().unwrap();
    let offered: Vec<Turn> = tape
        .iter()
        .filter(|turn| !turn.tools.is_empty())
        .cloned()
        .collect();
    assert_eq!(offered.len(), 3);
    (offered[1].clone(), offered[2].clone())
}

fn summarizing(turn: &Turn) -> String {
    let texts = builtin::prompts::standard();
    let roles: Vec<Role> = turn.messages.iter().map(|message| message.role).collect();
    assert!(roles.chunks(2).all(|pair| pair[0] == Role::User));
    assert!(roles.windows(2).all(|pair| pair[0] != pair[1]), "{roles:?}");
    let last = turn.messages.last().unwrap();
    assert_eq!(last.role, Role::User);
    let Some(Block::Reminder(asked)) = last.blocks.last() else {
        panic!("the last block holds no instructions: {:?}", last.blocks)
    };
    assert!(asked.starts_with(texts.summarizer), "{asked}");
    let before = &last.blocks[..last.blocks.len() - 1];
    let instructions = |block: &Block| matches!(block, Block::Reminder(text) if text.starts_with(texts.summarizer));
    assert!(!before.iter().any(instructions));
    asked.clone()
}

fn only_a_mark(item: &Value, mark: &str) -> bool {
    matches!(item, Value::Object(fields) if fields.len() == 1 && fields[0].0 == mark)
}

fn unmarked(value: &Value, mark: &str) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(key, _)| key != mark)
                .map(|(key, value)| (key.clone(), unmarked(value, mark)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .filter(|item| !only_a_mark(item, mark))
                .map(|item| unmarked(item, mark))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn open_list(items: &[Value]) -> String {
    let whole = Value::Array(items.to_vec()).to_json();
    whole.trim_end_matches(']').to_string()
}

fn outside(body: &Value, inside: &[&str]) -> Value {
    let Value::Object(fields) = body else {
        return body.clone();
    };
    let kept = fields
        .iter()
        .filter(|(key, _)| !inside.contains(&key.as_str()));
    Value::Object(kept.cloned().collect())
}

#[test]
fn the_tool_list_is_the_same_on_every_turn_whatever_the_mode_and_the_advisor() {
    let world = World::default();
    let (first, second) = two_turns(&world);
    let listed = |turn: &Turn| {
        let tools = turn.tools.iter().map(|tool| {
            Value::Object(vec![
                ("name".to_string(), Value::String(tool.name.clone())),
                (
                    "description".to_string(),
                    Value::String(tool.description.clone()),
                ),
                ("schema".to_string(), tool.schema.clone()),
            ])
        });
        Value::Array(tools.collect()).to_json()
    };
    assert_eq!(listed(&first), listed(&second));
    assert!(first.tools.iter().any(|tool| tool.name == "advisor"));
    assert_eq!(first.system, second.system);
    assert_eq!(first.conversation, second.conversation);
}

#[test]
fn a_compaction_sends_only_the_summarized_messages_with_the_instructions_in_the_last_one() {
    let world = World::default();
    let (main, compaction) = compaction_call(&world);
    summarizing(&compaction);
    let count = main.messages.len();
    assert_eq!(compaction.messages.len(), count);
    assert_eq!(compaction.messages[..count - 1], main.messages[..count - 1]);
    let (asked, sent) = (&compaction.messages[count - 1], &main.messages[count - 1]);
    assert_eq!(asked.blocks[..sent.blocks.len()], sent.blocks[..]);
    assert_eq!(asked.blocks.len(), sent.blocks.len() + 1);
    assert_eq!(compaction.conversation, main.conversation);
    assert_eq!(compaction.cache(), main.cache());
}

fn on_messages(turn: &Turn) -> Value {
    let mut body = builtin::ai_providers::wires::messages::body(turn);
    let mark = json::parse(r#"{"type":"ephemeral","ttl":"1h"}"#).unwrap();
    builtin::ai_providers::wires::messages::cache_marks(&mut body, Some(&mark));
    body
}

fn open_message(messages: &Value) -> String {
    let whole = messages.to_json();
    assert!(whole.ends_with("]}]"), "{whole}");
    whole.trim_end_matches("]}]").to_string()
}

fn messages_prefix(body: &Value) -> String {
    let body = unmarked(body, "cache_control");
    let field = |key: &str| body.get(key).cloned().unwrap_or(Value::Null).to_json();
    let messages = body.get("messages").and_then(Value::as_array).unwrap();
    format!(
        "{}{}{}",
        field("tools"),
        field("system"),
        open_list(messages)
    )
}

#[test]
fn a_later_turn_starts_with_the_bytes_of_the_earlier_one_on_the_messages_wire_after_a_mode_change()
{
    let world = World::default();
    let (first, second) = two_turns(&world);
    let (first, second) = (on_messages(&first), on_messages(&second));
    let (earlier, later) = (messages_prefix(&first), messages_prefix(&second));
    assert!(later.starts_with(&earlier), "{earlier}\n---\n{later}");
    assert!(later.len() > earlier.len());
    assert_eq!(first.get("tools"), second.get("tools"));
    let request = ["tools", "system", "messages"];
    assert_eq!(outside(&first, &request), outside(&second, &request));
    assert_eq!(
        first.get("cache_control").unwrap().to_json(),
        r#"{"type":"ephemeral","ttl":"1h"}"#
    );
}

#[test]
fn a_side_question_starts_with_the_bytes_of_the_main_request_on_the_messages_wire() {
    let world = World::default();
    let (main, aside) = aside_call(&world);
    let first = on_messages(&main);
    let body = on_messages(&aside);
    let (earlier, later) = (messages_prefix(&first), messages_prefix(&body));
    assert!(later.starts_with(&earlier), "{earlier}\n---\n{later}");
    assert_eq!(first.get("tools"), body.get("tools"));
    assert_eq!(first.get("system"), body.get("system"));
    let request = ["tools", "system", "messages"];
    assert_eq!(outside(&first, &request), outside(&body, &request));
    assert_eq!(aside.conversation, main.conversation);
}

#[test]
fn a_compaction_starts_with_the_bytes_of_the_main_request_up_to_its_instructions_on_the_messages_wire()
 {
    let world = World::default();
    let (main, compaction) = compaction_call(&world);
    let asked = summarizing(&compaction);
    let first = unmarked(&on_messages(&main), "cache_control");
    let body = unmarked(&on_messages(&compaction), "cache_control");
    let messages = |body: &Value| body.get("messages").cloned().unwrap();
    let earlier = open_message(&messages(&first));
    let later = messages(&body).to_json();
    let block = Value::Object(vec![
        ("type".to_string(), Value::String("text".to_string())),
        ("text".to_string(), Value::String(asked)),
    ]);
    assert_eq!(later, format!("{earlier},{}]}}]", block.to_json()));
    assert_eq!(first.get("tools"), body.get("tools"));
    assert_eq!(first.get("system"), body.get("system"));
    let request = ["tools", "system", "messages"];
    assert_eq!(outside(&first, &request), outside(&body, &request));
}
