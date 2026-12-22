use super::front::{object, text};
use json::Value;
use sdk::Show;

const LONGEST_TEXT: usize = 4_000;
const REST: &str = "the agent read the rest";

fn short(value: &str) -> Value {
    text(&sdk::cut(value, LONGEST_TEXT, REST))
}

fn prompt(args: &Value) -> &str {
    let given = args.get("prompt").or_else(|| args.get("message"));
    given.and_then(Value::as_str).unwrap_or_default()
}

pub fn event(show: &Show) -> Option<Value> {
    let fields = match show {
        Show::Call { id, name, args, .. } => vec![
            ("type", text("tool_use")),
            ("id", text(id)),
            ("name", text(name)),
            ("input", (*args).clone()),
        ],
        Show::Result {
            id,
            name,
            ok,
            text: said,
            ..
        } => vec![
            ("type", text("tool_result")),
            ("id", text(id)),
            ("name", text(name)),
            ("ok", Value::Bool(*ok)),
            ("text", short(said)),
        ],
        Show::Note(said) => vec![("type", text("note")), ("text", short(said))],
        Show::AgentStart {
            id,
            agent,
            label,
            args,
        } => vec![
            ("type", text("agent_start")),
            ("id", text(id)),
            ("agent", text(agent)),
            ("label", text(label)),
            ("prompt", text(prompt(args))),
        ],
        Show::AgentDone {
            id, ok, text: said, ..
        } => vec![
            ("type", text("agent_done")),
            ("id", text(id)),
            ("ok", Value::Bool(*ok)),
            ("text", short(said)),
        ],
        _ => return None,
    };
    Some(object(fields))
}
