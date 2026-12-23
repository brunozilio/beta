use super::{AFTER, Evidence, Owed, STOP, hooks};
use sdk::Past;
use sdk::hook::Agents;

fn evidence() -> Evidence {
    Evidence {
        event: AFTER,
        owed: Owed::default(),
    }
}

fn mapped(cluster: &str) -> Past {
    Past {
        tool: "ReviewMap".to_string(),
        args: format!(r#"{{"clusters":[{cluster}]}}"#),
        ok: true,
    }
}

const BARE: &str = r#"{"name":"Toggle","files":["web/Toggle.tsx"]}"#;

#[test]
fn a_screen_without_a_capture_is_named_and_the_answer_is_sent_back_only_once() {
    let evidence = evidence();
    let told = evidence.after("s", &mapped(BARE)).context.unwrap();
    assert!(
        told.contains("Toggle") && told.contains("uncaptured"),
        "{told}"
    );
    assert!(evidence.stopping("other").block.is_none());
    assert!(evidence.stopping("s").block.unwrap().contains("Toggle"));
    assert!(evidence.stopping("s").block.is_none());
}

#[test]
fn a_capture_a_reason_or_no_screen_says_nothing() {
    for cluster in [
        r#"{"name":"A","files":["web/Toggle.tsx"],"captures":[{"after":"a.png"}]}"#,
        r#"{"name":"A","files":["web/Toggle.tsx"],"uncaptured":"No browser here"}"#,
        r#"{"name":"A","files":["api/vault.ts"]}"#,
    ] {
        assert!(
            evidence().after("s", &mapped(cluster)).is_empty(),
            "{cluster}"
        );
    }
}

#[test]
fn a_corrected_map_owes_nothing_and_a_refused_call_changes_nothing() {
    let evidence = evidence();
    evidence.after("s", &mapped(BARE));
    let refused = Past {
        ok: false,
        ..mapped(r#"{"name":"A","files":["api/vault.ts"]}"#)
    };
    assert!(evidence.after("s", &refused).is_empty());
    let fixed = r#"{"name":"Toggle","files":["web/Toggle.tsx"],"uncaptured":"No browser"}"#;
    assert!(evidence.after("s", &mapped(fixed)).is_empty());
    assert!(evidence.stopping("s").block.is_none());
}

#[test]
fn it_listens_to_the_main_agent_after_a_tool_and_when_it_stops() {
    let hooks = hooks();
    let events: Vec<&str> = hooks.iter().map(|hook| hook.event()).collect();
    assert_eq!(events, [AFTER, STOP]);
    assert!(hooks.iter().all(|hook| hook.agents() == Agents::Main));
}
