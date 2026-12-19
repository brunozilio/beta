use super::*;
use crate::workflow::definition::{At, Case, Join, Kind};
use crate::workflow::expr::{Condition, Op};
use crate::workflow::policy::{Policy, Retry};

const ORDER: &str = r#"{
  "name": "order",
  "version": 2,
  "start": "charge",
  "max_transitions": 50,
  "nodes": [
    {"id": "charge", "kind": "step", "next": "fan",
     "policy": {"retry": {"max_attempts": 3, "initial": "1s"}, "start_to_close": "30s"},
     "undo": "refund", "on_error": "notify"},
    {"id": "refund", "kind": "step"},
    {"id": "notify", "kind": "step"},
    {"id": "fan", "kind": "parallel", "branches": ["pack", "mail"], "join": {"count": 1}, "next": "route"},
    {"id": "pack", "kind": "step"},
    {"id": "mail", "kind": "sleep", "duration": "5m"},
    {"id": "route", "kind": "branch",
     "cases": [{"when": {"path": "input.amount", "op": "gt", "value": 100}, "to": "approval"}],
     "otherwise": "deadline"},
    {"id": "approval", "kind": "signal", "name": "approved", "timeout": "7d", "next": "child"},
    {"id": "deadline", "kind": "until", "at": "input.deadline", "next": "fixed"},
    {"id": "fixed", "kind": "until", "at": 1700000000000},
    {"id": "child", "kind": "sub", "workflow": "ship", "version": 1, "on_error": "fixed"}
  ]
}"#;

fn refused(text: &str) -> String {
    parse(text).unwrap_err()
}

fn with_node(node: &str) -> String {
    format!(r#"{{"name":"w","version":1,"start":"a","nodes":[{node}]}}"#)
}

#[test]
fn reads_every_kind_of_node() {
    let definition = parse(ORDER).unwrap();
    assert_eq!(definition.name, "order");
    assert_eq!(definition.version, 2);
    assert_eq!(definition.max_transitions, 50);
    let Kind::Step {
        policy,
        undo,
        on_error,
    } = &definition.node("charge").unwrap().kind
    else {
        panic!("charge is a step");
    };
    assert_eq!(policy.retry.max_attempts, 3);
    assert_eq!(policy.retry.initial, 1_000);
    assert_eq!(policy.start_to_close, Some(30_000));
    assert_eq!(undo.as_deref(), Some("refund"));
    assert_eq!(on_error.as_deref(), Some("notify"));
}

#[test]
fn reads_the_kinds_that_route_and_wait() {
    let definition = parse(ORDER).unwrap();
    assert_eq!(
        definition.node("fan").unwrap().kind,
        Kind::Parallel {
            branches: vec!["pack".to_string(), "mail".to_string()],
            join: Join::Count(1),
        }
    );
    assert_eq!(
        definition.node("mail").unwrap().kind,
        Kind::Sleep { duration: 300_000 }
    );
    assert_eq!(
        definition.node("route").unwrap().kind,
        Kind::Branch {
            cases: vec![Case {
                when: Condition::Compare {
                    path: "input.amount".to_string(),
                    op: Op::Gt,
                    value: json::Value::Number(100.0),
                },
                to: "approval".to_string(),
            }],
            otherwise: Some("deadline".to_string()),
        }
    );
    assert_eq!(
        definition.node("approval").unwrap().kind,
        Kind::Signal {
            name: "approved".to_string(),
            timeout: Some(604_800_000),
        }
    );
    assert_eq!(
        definition.node("deadline").unwrap().kind,
        Kind::Until {
            at: At::Path("input.deadline".to_string())
        }
    );
    assert_eq!(
        definition.node("fixed").unwrap().kind,
        Kind::Until {
            at: At::Time(1_700_000_000_000)
        }
    );
    assert_eq!(
        definition.node("child").unwrap().kind,
        Kind::Sub {
            workflow: "ship".to_string(),
            version: 1,
            on_error: Some("fixed".to_string()),
        }
    );
}

#[test]
fn fills_the_defaults_a_hand_written_definition_leaves_out() {
    let definition = parse(&with_node(r#"{"id":"a","kind":"step"}"#)).unwrap();
    assert_eq!(definition.max_transitions, MAX_TRANSITIONS);
    assert_eq!(definition.nodes[0].kind, Kind::step());
    assert_eq!(definition.nodes[0].next, None);
    let fan = parse(&with_node(
        r#"{"id":"a","kind":"parallel","branches":["b"]}"#,
    ))
    .unwrap();
    assert_eq!(
        fan.nodes[0].kind,
        Kind::Parallel {
            branches: vec!["b".to_string()],
            join: Join::All
        }
    );
}

#[test]
fn writes_a_definition_that_reads_back_the_same() {
    let definition = parse(ORDER).unwrap();
    let text = write(&definition).to_json();
    assert_eq!(parse(&text).unwrap(), definition);
    let indented = write(&definition).to_indented(2);
    assert_eq!(parse(&indented).unwrap(), definition);
}

#[test]
fn writes_a_definition_built_in_code_like_one_written_by_hand() {
    let built = Definition {
        name: "w".to_string(),
        version: 1,
        start: "a".to_string(),
        nodes: vec![Node {
            id: "a".to_string(),
            kind: Kind::Step {
                policy: Policy {
                    retry: Retry {
                        max_attempts: 2,
                        ..Retry::default()
                    },
                    ..Policy::default()
                },
                undo: None,
                on_error: None,
            },
            next: Some("b".to_string()),
        }],
        max_transitions: 7,
    };
    let written = write(&built);
    assert_eq!(
        written.get("start").and_then(json::Value::as_str),
        Some("a")
    );
    let node = &written.get("nodes").unwrap().as_array().unwrap()[0];
    assert_eq!(node.get("kind").and_then(json::Value::as_str), Some("step"));
    assert_eq!(read(&written).unwrap(), built);
}

#[test]
fn refuses_text_that_is_not_json() {
    assert!(refused("{\"name\":").contains("not JSON"));
    assert!(refused("").contains("not JSON"));
    assert!(refused("[]").contains("definition must be a JSON object"));
    assert!(refused("null").contains("JSON object"));
}

#[test]
fn refuses_a_definition_missing_a_field_or_with_a_wrong_type() {
    let wrong = [
        (r#"{"version":1,"start":"a","nodes":[]}"#, "needs \"name\""),
        (
            r#"{"name":"w","start":"a","nodes":[]}"#,
            "needs \"version\"",
        ),
        (r#"{"name":"w","version":1,"nodes":[]}"#, "needs \"start\""),
        (r#"{"name":"w","version":1,"start":"a"}"#, "needs \"nodes\""),
        (
            r#"{"name":"w","version":"1","start":"a","nodes":[]}"#,
            "version must be a number",
        ),
        (
            r#"{"name":"w","version":0,"start":"a","nodes":[]}"#,
            "at least 1",
        ),
        (
            r#"{"name":"w","version":1.5,"start":"a","nodes":[]}"#,
            "whole number",
        ),
        (
            r#"{"name":"w","version":1,"start":"a","nodes":{}}"#,
            "must be a list",
        ),
        (r#"{"name":"","version":1,"start":"a","nodes":[]}"#, "empty"),
        (
            r#"{"name":"w","version":1,"start":"a","nodes":[],"max_transitions":0}"#,
            "at least 1",
        ),
        (
            r#"{"name":"w","version":1,"start":"a","nodes":[],"max_transitions":-3}"#,
            "whole number",
        ),
        (
            r#"{"name":"w","version":1,"start":"a","nodes":[],"owner":"me"}"#,
            "unknown field \"owner\"",
        ),
    ];
    for (text, expected) in wrong {
        let error = refused(text);
        assert!(error.contains(expected), "{text}: {error}");
    }
}

#[test]
fn refuses_an_unknown_kind_and_names_the_known_ones() {
    let error = refused(&with_node(r#"{"id":"a","kind":"loop"}"#));
    assert!(
        error.contains("node \"a\" has the kind \"loop\""),
        "{error}"
    );
    assert!(
        error.contains("step, parallel, branch, sleep, until, signal, sub"),
        "{error}"
    );
    let error = refused(&with_node(r#"{"id":"a"}"#));
    assert!(error.contains("has the kind nothing"), "{error}");
    let error = refused(&with_node(r#"{"kind":7}"#));
    assert!(error.contains("nodes[0] has the kind 7"), "{error}");
}

#[test]
fn refuses_a_node_with_a_field_its_kind_does_not_take() {
    let wrong = [
        (
            r#"{"id":"a","kind":"sleep","duration":1,"policy":{}}"#,
            "unknown field \"policy\"",
        ),
        (
            r#"{"id":"a","kind":"branch","cases":[],"next":"b"}"#,
            "unknown field \"next\"",
        ),
        (
            r#"{"id":"a","kind":"step","branches":["b"]}"#,
            "unknown field \"branches\"",
        ),
    ];
    for (node, expected) in wrong {
        let error = refused(&with_node(node));
        assert!(error.contains(expected), "{node}: {error}");
    }
}

const NODES_MISSING: &[(&str, &str)] = &[
    (r#"{"kind":"step"}"#, "needs \"id\""),
    (r#"{"id":"a","kind":"parallel"}"#, "needs \"branches\""),
    (
        r#"{"id":"a","kind":"parallel","branches":[]}"#,
        "at least one branch",
    ),
    (
        r#"{"id":"a","kind":"parallel","branches":["b"],"join":"most"}"#,
        "\"all\", \"any\"",
    ),
    (
        r#"{"id":"a","kind":"parallel","branches":["b"],"join":{"count":0}}"#,
        "at least 1",
    ),
    (
        r#"{"id":"a","kind":"parallel","branches":["b"],"join":{"min":1}}"#,
        "unknown field",
    ),
    (r#"{"id":"a","kind":"branch"}"#, "needs \"cases\""),
    (
        r#"{"id":"a","kind":"branch","cases":[]}"#,
        "at least one case",
    ),
    (
        r#"{"id":"a","kind":"branch","cases":[{"to":"b"}]}"#,
        "needs \"when\"",
    ),
    (
        r#"{"id":"a","kind":"branch","cases":[{"when":{"path":"input.x","op":"exists"}}]}"#,
        "needs \"to\"",
    ),
    (
        r#"{"id":"a","kind":"branch","cases":[{"when":{"path":"x","op":"exists"},"to":"b"}]}"#,
        "cases[0].when",
    ),
    (r#"{"id":"a","kind":"sleep"}"#, "needs \"duration\""),
    (
        r#"{"id":"a","kind":"sleep","duration":"soon"}"#,
        "node \"a\".duration",
    ),
    (r#"{"id":"a","kind":"until"}"#, "needs \"at\""),
    (
        r#"{"id":"a","kind":"until","at":"tomorrow"}"#,
        "must start with input",
    ),
    (
        r#"{"id":"a","kind":"until","at":1.5}"#,
        "whole milliseconds",
    ),
    (r#"{"id":"a","kind":"signal"}"#, "needs \"name\""),
    (
        r#"{"id":"a","kind":"signal","name":"go","timeout":true}"#,
        "milliseconds or a duration",
    ),
    (
        r#"{"id":"a","kind":"sub","workflow":"w"}"#,
        "needs \"version\"",
    ),
    (
        r#"{"id":"a","kind":"sub","version":1}"#,
        "needs \"workflow\"",
    ),
    (
        r#"{"id":"a","kind":"sub","workflow":"w","version":0}"#,
        "at least 1",
    ),
    (
        r#"{"id":"a","kind":"step","policy":{"retry":{"max_attempts":0}}}"#,
        "node \"a\": policy.retry",
    ),
    (
        r#"{"id":"a","kind":"step","undo":5}"#,
        "undo must be a string",
    ),
    (r#"{"id":"a","kind":"step","next":""}"#, "empty"),
    (r#""a""#, "nodes[0] has the kind nothing"),
];

#[test]
fn refuses_a_node_missing_what_its_kind_needs() {
    let wrong = NODES_MISSING;
    for (node, expected) in wrong {
        let error = refused(&with_node(node));
        assert!(error.contains(expected), "{node}: {error}");
    }
}

#[test]
fn survives_hostile_input_without_panicking() {
    let deep = format!("{}{}", "[".repeat(10_000), "]".repeat(10_000));
    let hostile = [
        deep.as_str(),
        "\u{0}",
        "{\"name\":\"\\ud800\"}",
        "{\"name\":\"w\",\"version\":1e999,\"start\":\"a\",\"nodes\":[]}",
        "{\"name\":\"w\",\"version\":1,\"start\":\"a\",\"nodes\":[null,true,1,\"x\",[]]}",
        "{\"name\":\"w\",\"version\":1,\"start\":\"a\",\"nodes\":[{\"id\":\"a\",\"kind\":\"step\",\"policy\":7}]}",
    ];
    for text in hostile {
        assert!(parse(text).is_err(), "{text:.40}");
    }
}

#[test]
fn reads_many_nodes_in_order() {
    let nodes: Vec<String> = (0..500)
        .map(|n| format!(r#"{{"id":"n{n}","kind":"step","next":"n{}"}}"#, n + 1))
        .collect();
    let text = format!(
        r#"{{"name":"w","version":1,"start":"n0","nodes":[{}]}}"#,
        nodes.join(",")
    );
    let definition = parse(&text).unwrap();
    assert_eq!(definition.nodes.len(), 500);
    assert_eq!(definition.nodes[499].id, "n499");
}
