use super::*;
use testkit::Memory;

#[test]
fn what_a_background_agent_shows_is_read_back_by_its_parent_in_order() {
    let disk = Memory::default();
    let feed = Feed {
        files: &disk,
        home: "/home",
    };
    let args = object(vec![("prompt", string("find the proxy"))]);
    let events = [
        Show::AgentStart {
            id: "scout-1",
            agent: "scout",
            label: "Look",
            args: &args,
        },
        Show::AgentStep {
            id: "scout-1",
            label: "Look",
            tool: "Grep",
            step: "grep proxy",
            tokens: 12,
        },
        Show::AgentResult {
            id: "scout-1",
            ok: true,
            text: "src/proxy.rs",
        },
        Show::AgentText {
            id: "scout-1",
            text: "Found it.",
        },
        Show::Note("not an agent event"),
        Show::AgentDone {
            id: "scout-1",
            label: "Look",
            ok: true,
            text: "report",
        },
    ];
    for event in &events {
        feed.record("scout-1-s1", event).unwrap();
    }
    let read = feed.read("scout-1-s1");
    let shown = format!("{read:?}");
    assert_eq!(read.len(), 5);
    for part in [
        "Start { id: \"scout-1\", agent: \"scout\", label: \"Look\", prompt: \"find the proxy\" }",
        "Step { id: \"scout-1\", step: \"grep proxy\", tokens: 12 }",
        "Result { id: \"scout-1\", ok: true, text: \"src/proxy.rs\" }",
        "Text { id: \"scout-1\", text: \"Found it.\" }",
        "Done { id: \"scout-1\", ok: true }",
    ] {
        assert!(shown.contains(part), "{part} missing in {shown}");
    }
    assert!(feed.read("other").is_empty());
    assert!(feed.record("../x", &events[0]).is_err());
}

#[test]
fn what_the_person_tells_a_background_agent_is_heard_once_in_order() {
    let disk = Memory::default();
    let feed = Feed {
        files: &disk,
        home: "/home",
    };
    feed.tell("scout-1-s1", "second", 20).unwrap();
    feed.tell("scout-1-s1", "first", 10).unwrap();
    assert_eq!(feed.heard("scout-1-s1"), ["first", "second"]);
    assert!(feed.heard("scout-1-s1").is_empty());
    assert!(feed.tell("../x", "no", 1).is_err());
}
