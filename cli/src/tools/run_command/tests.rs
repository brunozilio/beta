use super::{Queue, RunCommand};
use sdk::Tool;
use testkit::{Rig, args};

fn tool(queue: &Queue) -> RunCommand {
    RunCommand {
        queue: queue.clone(),
    }
}

#[test]
fn a_settings_command_is_kept_until_the_turn_ends_and_taken_once() {
    let queue = Queue::default();
    let input = args(r#"{"command":" /tools add sofik https://mcp.test/mcp oauth "}"#);
    let said = tool(&queue).run(&Rig::new().ctx(), &input).unwrap();
    assert!(said.contains("turn ends"));
    assert_eq!(
        queue.take(),
        ["/tools add sofik https://mcp.test/mcp oauth"]
    );
    assert!(queue.take().is_empty());
}

#[test]
fn a_command_outside_the_settings_or_without_a_slash_is_refused_and_never_kept() {
    let queue = Queue::default();
    let rig = Rig::new();
    for command in [
        "/exit",
        "/clear",
        "tools add x https://x.test",
        "/",
        "/toolsx",
    ] {
        let input = args(&format!(r#"{{"command":"{command}"}}"#));
        let refused = tool(&queue).run(&rig.ctx(), &input).unwrap_err();
        assert!(refused.contains("/tools, /provider"), "{refused}");
    }
    assert!(queue.take().is_empty());
}

#[test]
fn with_no_one_attending_the_command_is_refused_and_the_person_is_told_what_to_type() {
    let queue = Queue::default();
    let input = args(r#"{"command":"/tools add sofik https://mcp.test/mcp oauth"}"#);
    let refused = tool(&queue).run(&Rig::new().alone().ctx(), &input);
    assert!(refused.unwrap_err().contains("tell the person"));
    assert!(queue.take().is_empty());
}

#[test]
fn it_always_asks_even_where_edits_are_accepted() {
    let tool = tool(&Queue::default());
    assert!(!tool.read_only() && !tool.edits());
}
