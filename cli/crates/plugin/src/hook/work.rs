use crate::codec::{Fields, get, list};
use json::Value;
use sdk::hook::Work;

pub const MOST: usize = 8;

const AGENT: &str = "a plugin's hook cannot ask for an agent; ask with a message telling the model which agent to start";

const SHAPE: &str = "each entry of run is {\"kind\": \"message\", \"text\"} or {\"kind\": \"tool\", \"tool\", \"args\"}, the text and the tool's name not empty and args an object";

fn kind(name: &str) -> Fields {
    Fields::new().with("kind", &name.to_string())
}

fn one(work: &Work) -> Result<Value, String> {
    match work {
        Work::Message(text) => Ok(kind("message").with("text", text).done()),
        Work::Tool { tool, args } => Ok(kind("tool")
            .with("tool", tool)
            .value("args", args.clone())
            .done()),
        Work::Agent { .. } => Err(AGENT.to_string()),
    }
}

pub fn put(run: &[Work]) -> Result<Value, String> {
    let each: Result<Vec<Value>, String> = run.iter().map(one).collect();
    each.map(Value::Array)
}

fn named(value: &Value, name: &str) -> Result<String, String> {
    let found: String = get(value, name).map_err(|_| SHAPE.to_string())?;
    match found.trim().is_empty() {
        true => Err(SHAPE.to_string()),
        false => Ok(found),
    }
}

fn taken(value: &Value) -> Result<Work, String> {
    match value.get("kind").and_then(Value::as_str) {
        Some("message") => Ok(Work::Message(named(value, "text")?)),
        Some("tool") => {
            let args = value.get("args").filter(|args| args.as_object().is_some());
            Ok(Work::Tool {
                tool: named(value, "tool")?,
                args: args.cloned().ok_or(SHAPE)?,
            })
        }
        Some("agent") => Err(AGENT.to_string()),
        _ => Err(SHAPE.to_string()),
    }
}

pub fn take(answer: &Value) -> Result<Vec<Work>, String> {
    let listed = match answer.get("run") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(found) => list(found).map_err(|_| format!("run is a list; {SHAPE}"))?,
    };
    if listed.len() > MOST {
        return Err(format!(
            "run holds {} entries and a hook's answer takes {MOST} at most; ask for less at once",
            listed.len()
        ));
    }
    listed.iter().map(taken).collect()
}
