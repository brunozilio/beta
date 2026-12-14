use super::hooked::{Log, hooked};
use super::{World, field, same_prefix};
use sdk::hook::{Event, HookCtx, HookResult, Llm, Prefix, Replace};
use sdk::{Block, Message, Role};

fn summary(world: &World) {
    world
        .bench
        .answer(200, &["{\"text\":\"the summary\"}\n{\"done\":true}\n"]);
}

fn note(text: String) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::Reminder(text)],
    }
}

fn first_replaced(ctx: &HookCtx, prefix: Prefix) -> Result<HookResult, String> {
    let mut messages = ctx.core.messages();
    messages.truncate(1);
    messages.push(Message {
        role: Role::Assistant,
        blocks: vec![Block::Text("noted".to_string())],
    });
    messages.push(note("summarize".to_string()));
    let request = Llm {
        label: "compact",
        prefix,
        system: Some("you summarize"),
        messages: match prefix {
            Prefix::Main => messages,
            Prefix::None => vec![note("summarize".to_string())],
        },
        ..Llm::default()
    };
    let said = ctx.core.llm(request)?;
    Ok(HookResult {
        messages: Some(Replace {
            from: 0,
            to: Some(1),
            with: vec![note(said)],
        }),
        ..HookResult::default()
    })
}

fn compacting(ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
    match event {
        Event::ContextFull { window: 0, .. } => Err("no window".to_string()),
        Event::ContextFull { .. } => first_replaced(ctx, Prefix::None),
        Event::UserPromptSubmit { room, .. } if room.used >= 900 && room.window > 0 => {
            first_replaced(ctx, Prefix::Main)
        }
        Event::Compact { .. } => Ok(HookResult::block("nothing to summarize here")),
        _ => Ok(HookResult::default()),
    }
}

fn summarized(messages: &[Message]) -> bool {
    messages[0].blocks == vec![Block::Reminder("the summary".to_string())]
}

#[test]
fn a_turn_the_window_cannot_hold_asks_the_context_hooks_and_carries_on() {
    let log = Log::default();
    let world = World::default();
    let host = world.host();
    let kept = testkit::Kept::default();
    let mut hooks = vec![log.hook("short", "ContextFull", compacting)];
    hooks.extend(kept.hooks());
    let mut session = hooked(&host, hooks);
    world.done();
    session.send("first", None).unwrap();
    world.bench.answer(200, &["{\"error\":true}\n"]);
    summary(&world);
    world.done();
    let outcome = session.send("second", None).unwrap();
    assert_eq!(outcome.text, "done");
    assert!(summarized(session.messages()));
    assert_eq!(session.messages().len(), 4);
    let requests = world.bench.requests();
    assert_eq!(requests.len(), 4);
    assert_eq!(field(&requests[2], "tools"), "[]");
    assert_eq!(field(&requests[2], "system"), "\"you summarize\"");
    let id = session.id().to_string();
    let mut later = crate::Session::open(super::parts(), &host).unwrap();
    later
        .resume(
            &id,
            crate::Resumed {
                messages: kept.load(&id),
                ..crate::Resumed::default()
            },
        )
        .unwrap();
    assert_eq!(later.messages(), session.messages());
}

#[test]
fn a_prompt_hook_told_the_room_may_replace_the_conversation_before_the_message_on_the_main_prefix()
{
    let log = Log::default();
    let world = World::default();
    let host = world.host();
    let mut session = hooked(
        &host,
        vec![log.hook("short", "UserPromptSubmit", compacting)],
    );
    world.bench.answer(
        200,
        &["{\"text\":\"done\"}\n{\"output\":1,\"input\":950}\n{\"done\":true}\n"],
    );
    session.send("first", None).unwrap();
    summary(&world);
    world.done();
    session.send("second", None).unwrap();
    assert!(summarized(session.messages()));
    let requests = world.bench.requests();
    assert_eq!(requests.len(), 3);
    same_prefix(&requests[0], &requests[1]);
    assert!(requests[1].contains("\"messages\":3"), "{}", requests[1]);
}

#[test]
fn a_compaction_a_hook_refuses_fails_with_its_reason_and_changes_nothing() {
    let log = Log::default();
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, vec![log.hook("short", "Compact", compacting)]);
    world.done();
    session.send("first", None).unwrap();
    let before = session.messages().to_vec();
    let failed = session.compact("").unwrap_err();
    assert_eq!(failed.message, "nothing to summarize here");
    assert_eq!(session.messages(), before);
}

#[test]
fn a_compaction_no_hook_answers_changes_nothing() {
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, Vec::new());
    world.done();
    session.send("first", None).unwrap();
    assert_eq!(session.compact(""), Ok(false));
    assert_eq!(world.bench.requests().len(), 1);
}
