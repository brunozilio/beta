use super::{Scope, Stop, Turn, gather, turn_json};
use crate::log::Log;
use crate::spend::Call;
use sdk::{Block, Message, Role, Usage};
use testkit::{Kept, Shelf, said};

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

fn shelf() -> (Shelf, Kept) {
    let (shelf, kept) = (Shelf::default(), Kept::default());
    let log = Log { store: &shelf };
    kept.append("0001000-old", &[said("old"), reply("x")]);
    log.spent("0001000-old", &call("main", 1_500, 100)).unwrap();
    kept.append("0005000-new", &[said("new"), reply("y")]);
    for (part, at) in [("main", 5_100), ("compact", 5_200), ("compact", 5_300)] {
        log.spent("0005000-new", &call(part, at, 400)).unwrap();
    }
    log.spent("0005000-new", &call("main", 5_400, 400)).unwrap();
    log.spent("0005000-new", &call("compact", 5_500, 400))
        .unwrap();
    log.note("0005000-new", &turn_json(&turn(5_600, Stop::Result)))
        .unwrap();
    log.note("0005000-new", &turn_json(&turn(5_700, Stop::Cancelled)))
        .unwrap();
    (shelf, kept)
}

fn measured(scope: &Scope) -> super::Metrics {
    let (shelf, kept) = shelf();
    let load = |id: &str| Ok(kept.load(id));
    gather(&shelf, (kept.ids(), &load), scope)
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
