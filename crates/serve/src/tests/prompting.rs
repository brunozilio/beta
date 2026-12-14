use super::{Channel, LISTENS, connect, hello, opening};
use json::Value;

pub(super) fn told(ctx: &Value) -> String {
    let number = ctx
        .get("turn")
        .and_then(|turn| turn.get("number"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let by = ctx.get("by");
    let field = |name: &str| {
        by.and_then(|by| by.get(name))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    format!(
        "tool in turn {number} by {} {}",
        field("kind"),
        field("thread")
    )
}

#[test]
fn a_tool_is_told_the_turn_it_runs_in_and_who_started_it() {
    let connected = connect(Channel::default());
    hello(&connected, LISTENS);
    connected.ask("session.open", &opening("null")).unwrap();
    connected
        .ask(
            "session.send",
            "{\"session\":\"s-1\",\"prompt\":{\"text\":\"note it\"}}",
        )
        .unwrap();
    let heard = connected.channel.heard();
    assert!(
        heard.contains(&"tool in turn 1 by agent main".to_string()),
        "{heard:?}"
    );
}

#[test]
fn images_that_are_not_a_list_of_images_refuse_the_message() {
    let connected = connect(Channel::default());
    hello(&connected, LISTENS);
    connected.ask("session.open", &opening("null")).unwrap();
    let refused = connected
        .ask(
            "session.send",
            "{\"session\":\"s-1\",\"prompt\":{\"text\":\"look\",\"images\":\"a.png\"}}",
        )
        .unwrap_err();
    assert!(
        refused.message.starts_with("prompt.images"),
        "{}",
        refused.message
    );
}
