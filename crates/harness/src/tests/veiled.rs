use super::{World, parts};
use crate::Session;
use sdk::ports::Files;
use sdk::{Block, Veil};

struct Swap;

impl Veil for Swap {
    fn hide(&self, text: &str) -> String {
        text.replace("hunter2", "⟦secret:1⟧")
    }

    fn reveal(&self, text: &str) -> String {
        text.replace("⟦secret:1⟧", "hunter2")
    }

    fn note(&self) -> Option<&str> {
        Some("Codes stand for hidden values.")
    }
}

#[test]
fn the_model_never_gets_the_value_and_its_calls_run_with_it() {
    let world = World::default();
    let host = world.host();
    let mut veiled = parts();
    veiled.veil = Some(Box::new(Swap));
    let mut session = Session::open(veiled, &host).unwrap();
    let key = [("key".to_string(), "sk-test".to_string())];
    session.connect("lines", &key).unwrap();
    session.set_model("lines:m1").unwrap();
    world.call("note", r#"{"path":"⟦secret:1⟧.txt"}"#);
    world.bench.answer(
        200,
        &["{\"text\":\"saved ⟦secret:1⟧.txt\"}\n{\"done\":true}\n"],
    );
    let outcome = session.send("my password is hunter2", None).unwrap();
    let sent = world.bench.requests().join("\n");
    assert!(!sent.contains("hunter2"), "{sent}");
    assert!(sent.contains("Codes stand for hidden values."), "{sent}");
    assert!(world.disk.exists("/work/hunter2.txt"));
    assert_eq!(outcome.text, "saved hunter2.txt");
    assert!(world.screen.said().contains("saved hunter2.txt"));
    let called = session.messages().iter().flat_map(|each| &each.blocks).any(|block| {
        matches!(block, Block::ToolUse { input, .. } if input.to_json().contains("hunter2.txt"))
    });
    assert!(called);
}
