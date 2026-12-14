use super::valid;
use crate::metrics::fields::{object, string, text};
use json::Value;
use sdk::Message;
use sdk::transcript::{message_from, message_json};

const NOT_A_TASK: &str = "the background task name is not valid; start the agent again";

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub parent: String,
    pub id: String,
    pub agent: String,
    pub label: String,
    pub prompt: String,
    pub metadata: Value,
    pub history: Vec<Message>,
    pub quiet: bool,
    pub root: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

fn given(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn kept(given: Option<&str>) -> Value {
    given.map_or(Value::Null, string)
}

pub fn task_path(home: &str, name: &str) -> Result<String, String> {
    if !valid(name) {
        return Err(NOT_A_TASK.to_string());
    }
    Ok(format!("{home}/agents/tasks/{name}.json"))
}

impl Task {
    pub fn read(value: &Value) -> Result<Task, String> {
        let history = value.get("history").and_then(Value::as_array);
        let history = history.unwrap_or_default().iter().map(message_from);
        Ok(Task {
            parent: text(value, "parent").to_string(),
            id: text(value, "id").to_string(),
            agent: text(value, "agent").to_string(),
            label: text(value, "label").to_string(),
            prompt: text(value, "prompt").to_string(),
            metadata: value.get("metadata").cloned().unwrap_or(Value::Null),
            history: history.collect::<Result<_, _>>()?,
            quiet: matches!(value.get("quiet"), Some(Value::Bool(true))),
            root: given(value, "root"),
            model: given(value, "model"),
            effort: given(value, "effort"),
        })
    }

    pub fn value(&self) -> Value {
        let history = self.history.iter().map(message_json).collect();
        object(vec![
            ("parent", string(&self.parent)),
            ("id", string(&self.id)),
            ("agent", string(&self.agent)),
            ("label", string(&self.label)),
            ("prompt", string(&self.prompt)),
            ("metadata", self.metadata.clone()),
            ("history", Value::Array(history)),
            ("quiet", Value::Bool(self.quiet)),
            ("root", kept(self.root.as_deref())),
            ("model", kept(self.model.as_deref())),
            ("effort", kept(self.effort.as_deref())),
        ])
    }
}
