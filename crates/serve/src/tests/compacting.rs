use super::{Channel, connect, hello, opening};
use json::Value;

pub(super) const SUMMARY: &str = "{\"messages\":{\"from\":0,\"to\":null,\"with\":[{\"role\":\"user\",\"blocks\":[{\"type\":\"text\",\"text\":\"summary\"}]}]}}";
pub(super) const WAKE: &str = "{\"run\":[{\"kind\":\"message\",\"text\":\"build finished\"}]}";

const KEPT: &str = "{\"messages\":[{\"role\":\"user\",\"blocks\":[{\"type\":\"text\",\"text\":\"before\"}]},{\"role\":\"assistant\",\"blocks\":[{\"type\":\"text\",\"text\":\"ok\"}]}]}";
const MODE: &str = "{\"id\":3,\"name\":\"mode\",\"event\":\"Mode\"}";
const HOOKED: &str = "{\"id\":3,\"name\":\"compact\",\"event\":\"Compact\"},{\"id\":4,\"name\":\"idle\",\"event\":\"Idle\"}";
const LISTENS: &str = "[\"PreToolUse\",\"MessagesAppended\",\"Compact\",\"Idle\"]";

fn count(connected: &super::Connected) -> Option<usize> {
    let messages = connected
        .ask("session.messages", "{\"session\":\"s-1\"}")
        .unwrap();
    messages.as_array().map(<[Value]>::len)
}

#[test]
fn compacting_fires_the_compact_hooks_and_their_messages_replace_the_conversation() {
    let connected = connect(Channel::default());
    hello(&connected, LISTENS);
    let opened = opening(KEPT).replace(MODE, HOOKED);
    connected.ask("session.open", &opened).unwrap();
    let compacted = connected
        .ask(
            "session.compact",
            "{\"session\":\"s-1\",\"focus\":\"the plan\"}",
        )
        .unwrap();
    assert_eq!(compacted, Value::Bool(true));
    assert_eq!(count(&connected), Some(1));
    assert!(
        connected
            .channel
            .heard()
            .contains(&"hook Compact".to_string())
    );
}

#[test]
fn with_no_compact_hook_there_is_nothing_to_compact_and_the_conversation_stays() {
    let connected = connect(Channel::default());
    hello(&connected, "[\"PreToolUse\",\"MessagesAppended\",\"Mode\"]");
    connected.ask("session.open", &opening(KEPT)).unwrap();
    let compacted = connected
        .ask("session.compact", "{\"session\":\"s-1\"}")
        .unwrap();
    assert_eq!(compacted, Value::Bool(false));
    assert_eq!(count(&connected), Some(2));
}

#[test]
fn a_waiting_session_fires_idle_and_says_whether_a_hook_asked_to_wake_it() {
    let connected = connect(Channel::default());
    hello(&connected, "[\"PreToolUse\",\"MessagesAppended\",\"Mode\"]");
    connected.ask("session.open", &opening("null")).unwrap();
    let quiet = connected.ask("session.waiting", "{\"session\":\"s-1\"}");
    assert_eq!(quiet.unwrap(), Value::Bool(false));
    let woken = connect(Channel::default());
    hello(&woken, LISTENS);
    woken
        .ask("session.open", &opening("null").replace(MODE, HOOKED))
        .unwrap();
    let asked = woken.ask("session.waiting", "{\"session\":\"s-1\"}");
    assert_eq!(asked.unwrap(), Value::Bool(true));
    assert!(woken.channel.heard().contains(&"hook Idle".to_string()));
}
