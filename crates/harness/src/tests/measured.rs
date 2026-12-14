use super::World;
use super::hooked::hooked;
use sdk::hook::{Ending, Event, Hook, HookCtx, HookResult};
use std::sync::{Arc, Mutex};

type Seen = Arc<Mutex<Vec<String>>>;

struct Heard(&'static str, Seen);

impl Hook for Heard {
    fn name(&self) -> &str {
        self.0
    }

    fn event(&self) -> &str {
        self.0
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let line = match event {
            Event::TurnEnd {
                outcome,
                asked,
                calls,
                began_ms,
                ..
            } => {
                let parts: Vec<&str> = calls.iter().map(|call| call.part.as_str()).collect();
                let ended = match outcome {
                    Ending::Answered(text) => format!("answered {text}"),
                    other => format!("{other:?}"),
                };
                format!(
                    "{ended} | {} | asked {asked} | {}",
                    parts.join(","),
                    *began_ms >= 0
                )
            }
            Event::SubagentStop {
                agent, messages, ..
            } => format!("{agent} {}", messages.len()),
            Event::PostModelCall { call, .. } => format!("{} {}", call.part, call.model),
            _ => String::new(),
        };
        runtime::held(&self.1).push(line);
        Ok(HookResult::default())
    }
}

fn heard(events: &[&'static str]) -> (Vec<Box<dyn Hook>>, Seen) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let hooks = events
        .iter()
        .map(|event| Box::new(Heard(event, Arc::clone(&seen))) as Box<dyn Hook>);
    (hooks.collect(), seen)
}

#[test]
fn the_end_of_a_turn_carries_how_it_ended_and_every_call_it_made() {
    let world = World::default();
    let host = world.host();
    let (hooks, seen) = heard(&["TurnEnd", "PostModelCall"]);
    let mut session = hooked(&host, hooks);
    world.call("look", "{}");
    world.bench.answer(
        200,
        &["{\"text\":\"checked\\nresult: it works\"}\n{\"output\":3}\n{\"done\":true}\n"],
    );
    session.send("does it work?", None).unwrap();
    let seen = runtime::held(&seen).clone();
    assert_eq!(
        seen,
        vec![
            "main lines:m1",
            "main lines:m1",
            "answered checked\nresult: it works | main,main | asked 0 | true",
        ]
    );
}

#[test]
fn a_cancelled_turn_ends_as_cancelled() {
    let world = World::default();
    let host = world.host();
    let (hooks, seen) = heard(&["TurnEnd"]);
    let mut session = hooked(&host, hooks);
    world.screen.cancel();
    session.send("hi", None).unwrap();
    let seen = runtime::held(&seen).clone();
    assert_eq!(seen.len(), 1);
    assert!(seen[0].starts_with("Cancelled"), "{seen:?}");
}

#[test]
fn a_helper_that_ends_names_its_agent_and_hands_over_what_it_did() {
    let world = World::default();
    let host = world.host();
    let (hooks, seen) = heard(&["SubagentStop"]);
    let mut session = hooked(&host, hooks);
    world.call(
        "Agent",
        r#"{"subagent_type":"scout","description":"Look around","prompt":"look"}"#,
    );
    world.call("look", "{}");
    world
        .bench
        .answer(200, &["{\"text\":\"all clear\"}\n{\"done\":true}\n"]);
    world
        .bench
        .answer(200, &["{\"text\":\"done\"}\n{\"done\":true}\n"]);
    session.send("check", None).unwrap();
    assert_eq!(*runtime::held(&seen), vec!["scout 4".to_string()]);
}

struct FirstEdit(Seen);

impl Hook for FirstEdit {
    fn name(&self) -> &str {
        "first edit"
    }

    fn event(&self) -> &str {
        "TurnEnd"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::TurnEnd { first_edit_ms, .. } = event {
            runtime::held(&self.0).push(format!("{}", first_edit_ms.is_some()));
        }
        Ok(HookResult::default())
    }
}

#[test]
fn the_first_edit_of_a_turn_is_a_call_to_a_tool_that_edits_whatever_its_name() {
    let world = World::default();
    let host = world.host();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut session = hooked(&host, vec![Box::new(FirstEdit(Arc::clone(&seen)))]);
    world.call("look", "{}");
    world.done();
    session.send("look", None).unwrap();
    world.screen.answer(sdk::Answer::Yes);
    world.call("note", r#"{"path":"a.txt"}"#);
    world.done();
    session.send("write it down", None).unwrap();
    assert_eq!(*runtime::held(&seen), vec!["false", "true"]);
}
