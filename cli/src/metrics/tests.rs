use super::{Helped, Scope, Stop, Turn, gather, helped_json, turn_json};
use sdk::spend::{Call, call_json};
use sdk::{Block, Message, Role, Usage};
use testkit::{Memory, said};

fn call(part: &str, at: i64, output: u64) -> Call {
    Call {
        part: part.to_string(),
        model: "claude:claude-opus-5-5".to_string(),
        at,
        took: 1_000,
        usage: Usage {
            input: Some(10),
            output: Some(output),
            cache_read: Some(90),
            cache_write: Some(0),
            ..Usage::default()
        },
        cost: Some(0.5),
        task: None,
    }
}

fn reply(text: &str) -> Message {
    Message {
        role: Role::Assistant,
        blocks: vec![Block::Text(text.to_string())],
    }
}

fn turn(at: i64, stop: Stop) -> Turn {
    Turn {
        at,
        took: 5_000,
        stop,
        steps: 1,
        ..Turn::default()
    }
}

fn measured(scope: &Scope) -> super::Metrics {
    let files = Memory::default();
    let store = crate::store::kept(&files, "/home");
    store
        .append("0001000-old", &[said("old"), reply("x")])
        .unwrap();
    let spent = |id: &str, call: &Call| store.spend(id, &call_json(call)).unwrap();
    spent("0001000-old", &call("main", 1_500, 100));
    store
        .append("0005000-new", &[said("new"), reply("y")])
        .unwrap();
    for (part, at) in [("main", 5_100), ("compact", 5_200), ("compact", 5_300)] {
        spent("0005000-new", &call(part, at, 400));
    }
    spent("0005000-new", &call("main", 5_400, 400));
    spent("0005000-new", &call("compact", 5_500, 400));
    for (at, stop) in [(5_600, Stop::Result), (5_700, Stop::Cancelled)] {
        store
            .spend("0005000-new", &turn_json(&turn(at, stop)))
            .unwrap();
    }
    gather(&store, scope)
}

#[test]
fn every_session_counts_when_no_period_is_given() {
    let metrics = measured(&Scope {
        since: 0,
        only: None,
    });
    assert_eq!(metrics.sessions, 2);
    assert_eq!(metrics.spent.calls, 6);
    assert_eq!(metrics.seen.turns, 2);
    assert_eq!(metrics.compactions, 2);
    assert_eq!(metrics.main_output, 900);
    assert_eq!(metrics.turns.len(), 2);
    assert_eq!(metrics.resolved(), 1);
    assert_eq!(metrics.spent.hit_rate(), Some(0.9));
}

#[test]
fn a_period_keeps_only_the_sessions_and_calls_it_covers() {
    let metrics = measured(&Scope {
        since: 5_350,
        only: None,
    });
    assert_eq!(metrics.sessions, 1);
    assert_eq!(metrics.spent.calls, 2);
    assert_eq!(metrics.compactions, 1);
    assert_eq!(metrics.turns.len(), 2);
}

#[test]
fn one_session_can_be_measured_alone() {
    let only = Scope {
        since: 0,
        only: Some("0001000-old"),
    };
    let metrics = measured(&only);
    assert_eq!((metrics.sessions, metrics.spent.calls), (1, 1));
    assert!(metrics.turns.is_empty());
    assert_eq!(metrics.reasoning(), 100 - metrics.seen.visible);
}

#[test]
fn each_agent_counts_its_runs_inside_the_period() {
    let files = Memory::default();
    let store = crate::store::kept(&files, "/home");
    store
        .append("0001000-s", &[said("go"), reply("x")])
        .unwrap();
    for (agent, at) in [("explore", 1_100), ("plan", 1_200), ("explore", 9_000)] {
        let helped = Helped {
            at,
            agent: agent.to_string(),
            seen: Default::default(),
        };
        store.spend("0001000-s", &helped_json(&helped)).unwrap();
    }
    let runs = |since| gather(&store, &Scope { since, only: None }).agents;
    let named = |name: &str, count| (name.to_string(), count);
    assert_eq!(runs(0), vec![named("explore", 2), named("plan", 1)]);
    assert_eq!(runs(5_000), vec![named("explore", 1)]);
}

#[test]
fn a_resumed_session_leaves_out_what_was_said_before_the_period() {
    let files = Memory::default();
    let store = crate::store::kept(&files, "/home");
    let old = [said("old"), reply("x")];
    let new = [said("new"), reply("y")];
    store.append("0001000-s", &old).unwrap();
    let ended = super::Ended {
        messages: 2,
        last: crate::store::fingerprint(&old[1]),
    };
    let first = Turn {
        ended: Some(ended),
        ..turn(1_500, Stop::Done)
    };
    store.spend("0001000-s", &turn_json(&first)).unwrap();
    store.append("0001000-s", &new).unwrap();
    store
        .spend("0001000-s", &turn_json(&turn(9_000, Stop::Done)))
        .unwrap();
    let steps = |since| gather(&store, &Scope { since, only: None }).seen.steps;
    assert_eq!((steps(0), steps(5_000)), (2, 1));
}
