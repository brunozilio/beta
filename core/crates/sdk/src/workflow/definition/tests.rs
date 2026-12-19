use super::*;

#[test]
fn a_join_holds_by_its_rule() {
    assert!(Join::All.holds(3, 3));
    assert!(!Join::All.holds(2, 3));
    assert!(Join::Any.holds(1, 3));
    assert!(!Join::Any.holds(0, 3));
    assert!(Join::Count(2).holds(2, 3));
    assert!(!Join::Count(2).holds(1, 3));
}

#[test]
fn finds_a_node_by_its_id() {
    let definition = Definition {
        name: "w".to_string(),
        version: 1,
        start: "a".to_string(),
        nodes: vec![Node {
            id: "a".to_string(),
            kind: Kind::step(),
            next: None,
        }],
        max_transitions: MAX_TRANSITIONS,
    };
    assert_eq!(
        definition.node("a").map(|node| node.kind.name()),
        Some("step")
    );
    assert!(definition.node("b").is_none());
}

#[test]
fn a_plain_step_has_the_default_policy_and_nothing_to_undo() {
    assert_eq!(
        Kind::step(),
        Kind::Step {
            policy: Policy::default(),
            undo: None,
            on_error: None,
        }
    );
}
