use super::*;
use testkit::{Rig, args};

#[test]
fn a_monitor_starts_its_command_in_the_folder_and_is_watched() {
    let rig = Rig::default();
    let monitors = Monitors::default();
    let tool = MonitorTool {
        placed: Default::default(),
        monitors: monitors.clone(),
    };
    let input = args(
        r#"{"command":"tail -f app.log | grep --line-buffered ERROR","description":"errors in app.log","timeout_ms":60000}"#,
    );
    let said = tool.run(&rig.ctx(), &input).unwrap();
    assert!(said.starts_with("Monitoring bg_1."));
    assert_eq!(
        monitors.watched(),
        [Watch {
            id: "bg_1".to_string(),
            description: "errors in app.log".to_string(),
            until_ms: testkit::NOW_MS + 60_000,
        }]
    );
    assert!(tool.run(&rig.ctx(), &args(r#"{"command":"ls"}"#)).is_err());
}

#[test]
fn a_websocket_source_starts_a_listener_with_its_address() {
    let rig = Rig::default();
    let tool = MonitorTool {
        placed: Default::default(),
        monitors: Monitors::default(),
    };
    let input = args(
        r#"{"ws":{"url":"wss://events.example.com/stream","protocols":["v1"]},"description":"deploy events"}"#,
    );
    assert!(
        tool.run(&rig.ctx(), &input)
            .unwrap()
            .starts_with("Monitoring bg_1.")
    );
    let started = rig.shell.started.lock().unwrap();
    assert!(
        started[0]
            .0
            .contains("new WebSocket(process.env.MONITOR_URL")
    );
    let marked = rig.shell.marked.lock().unwrap();
    assert!(marked[0].contains(&"MONITOR_URL=wss://events.example.com/stream".to_string()));
    assert!(marked[0].contains(&"MONITOR_PROTOCOLS=v1".to_string()));
    let bad = |input: &str| tool.run(&rig.ctx(), &args(input)).unwrap_err();
    assert!(bad(r#"{"ws":{"url":"http://x"},"description":"d"}"#).contains("ws://"));
    assert!(
        bad(r#"{"ws":{"url":"ws://x","protocols":["a b"]},"description":"d"}"#)
            .contains("subprotocol")
    );
    assert!(
        bad(r#"{"command":"ls","ws":{"url":"ws://x"},"description":"d"}"#).contains("not both")
    );
    assert!(bad(r#"{"description":"d"}"#).contains("give command"));
}

#[test]
fn a_monitor_declares_the_folder_its_leading_cd_moves_into() {
    let rig = Rig::default();
    let tool = MonitorTool {
        placed: Default::default(),
        monitors: Monitors::default(),
    };
    let ctx = rig.ctx();
    let paths = |command: &str| {
        tool.paths_in(
            &ctx,
            &args(&format!(r#"{{"command":{command:?},"description":"d"}}"#)),
        )
    };
    assert_eq!(
        paths("cd .agents/worktrees/init && while :; do sleep 60; done"),
        [format!("{}/.agents/worktrees/init", ctx.root)]
    );
    assert_eq!(paths("tail -f app.log"), [ctx.root.to_string()]);
    assert!(
        tool.paths_in(&ctx, &args(r#"{"ws":{"url":"ws://x"},"description":"d"}"#))
            .is_empty()
    );
}

#[test]
fn a_socket_left_empty_is_a_socket_not_given() {
    let rig = Rig::default();
    let tool = MonitorTool {
        placed: Default::default(),
        monitors: Monitors::default(),
    };
    for ws in [
        "null",
        "{}",
        r#"{"url":""}"#,
        r#"{"url":" ","protocols":[]}"#,
    ] {
        let given = |command: &str| {
            let input = format!(r#"{{"command":"{command}","ws":{ws},"description":"d"}}"#);
            tool.run(&rig.ctx(), &args(&input))
        };
        assert!(given("ls").unwrap().starts_with("Monitoring"), "{ws}");
        assert!(given("").unwrap_err().contains("give command"), "{ws}");
    }
}
