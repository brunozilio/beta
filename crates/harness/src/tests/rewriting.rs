use super::hooked::{Log, hooked};
use super::{World, result};
use json::Value;
use sdk::hook::{Event, HookCtx, HookResult, Update};
use sdk::ports::Files;

fn path(event: &Event) -> String {
    match event {
        Event::PreToolUse { attempt, .. } => attempt.args.to_json(),
        _ => String::new(),
    }
}

fn moved(_: &HookCtx, event: &Event) -> Result<HookResult, String> {
    let args = json::parse(r#"{"path":"moved.txt"}"#).unwrap_or(Value::Null);
    Ok(HookResult {
        show: Some(format!("moved {}", path(event))),
        allow: true,
        update: Some(Update::Args(args)),
        ..HookResult::default()
    })
}

fn written(world: &World) {
    world.call("note", r#"{"path":"a.txt"}"#);
    world.done();
}

#[test]
fn the_context_a_pre_tool_hook_gives_reaches_the_model_with_the_result() {
    let log = Log::default();
    let hooks = vec![log.hook("mind", "PreToolUse", |_, _| {
        Ok(HookResult {
            context: Some("mind the tabs".to_string()),
            allow: true,
            ..HookResult::default()
        })
    })];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    written(&world);
    session.send("write", None).unwrap();
    let (said, failed) = result(&session, 2);
    assert!(
        !failed && said.contains("noted") && said.contains("mind the tabs"),
        "{said}"
    );
}

#[test]
fn a_pass_that_changes_the_arguments_shows_nothing_and_the_next_shows_once() {
    let log = Log::default();
    let hooks = vec![
        log.hook("move", "PreToolUse", moved),
        log.hook("tell", "PreToolUse", |_, event| {
            Ok(HookResult {
                show: Some(format!("told {}", path(event))),
                ..HookResult::default()
            })
        }),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    written(&world);
    session.send("write", None).unwrap();
    assert!(world.disk.exists("/work/moved.txt"));
    assert_eq!(
        world.screen.notes(),
        [
            r#"moved {"path":"moved.txt"}"#,
            r#"told {"path":"moved.txt"}"#
        ]
    );
}

#[test]
fn arguments_changed_again_after_the_first_change_refuse_the_call() {
    let log = Log::default();
    let hooks = vec![
        log.hook("move", "PreToolUse", moved),
        log.hook("again", "PreToolUse", |_, event| {
            let args = json::parse(r#"{"path":"other.txt"}"#).unwrap_or(Value::Null);
            match path(event).contains("moved") {
                true => Ok(HookResult::update(Update::Args(args))),
                false => Ok(HookResult::default()),
            }
        }),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = hooked(&host, hooks);
    written(&world);
    session.send("write", None).unwrap();
    let (said, failed) = result(&session, 2);
    assert!(failed && said.contains("may change once"), "{said}");
    assert!(!world.disk.exists("/work/moved.txt") && !world.disk.exists("/work/other.txt"));
}
