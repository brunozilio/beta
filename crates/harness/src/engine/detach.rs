use super::threads::Thread;
use super::{Engine, Place};
use crate::codec::{object, string, text};
use crate::log::valid;
use crate::relay::Relay;
use json::Value;
use sdk::Message;
use sdk::transcript::{message_from, message_json};
use std::sync::atomic::Ordering;

const NO_LAUNCHER: &str =
    "this program cannot start background agents here; run the agent without background";
const NOT_A_TASK: &str = "the background task name is not valid; start the agent again";

pub struct Task {
    pub parent: String,
    pub id: String,
    pub agent: String,
    pub label: String,
    pub prompt: String,
    pub mode: usize,
    pub history: Vec<Message>,
    pub quiet: bool,
    pub place: Place,
}

fn given(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

pub fn task_path(home: &str, name: &str) -> Result<String, String> {
    if !valid(name) {
        return Err(NOT_A_TASK.to_string());
    }
    Ok(format!("{home}/agents/tasks/{name}.json"))
}

impl Task {
    pub fn read(value: &Value) -> Result<Task, String> {
        let mode = value.get("mode").and_then(Value::as_f64).unwrap_or(0.0);
        let history = value.get("history").and_then(Value::as_array);
        let history = history.unwrap_or_default().iter().map(message_from);
        Ok(Task {
            parent: text(value, "parent").to_string(),
            id: text(value, "id").to_string(),
            agent: text(value, "agent").to_string(),
            label: text(value, "label").to_string(),
            prompt: text(value, "prompt").to_string(),
            mode: mode as usize,
            history: history.collect::<Result<_, _>>()?,
            quiet: matches!(value.get("quiet"), Some(Value::Bool(true))),
            place: Place {
                root: given(value, "root"),
                model: given(value, "model"),
                effort: given(value, "effort"),
                started_by: Vec::new(),
            },
        })
    }

    fn value(&self) -> Value {
        let history = self.history.iter().map(message_json).collect();
        object(vec![
            ("parent", string(&self.parent)),
            ("id", string(&self.id)),
            ("agent", string(&self.agent)),
            ("label", string(&self.label)),
            ("prompt", string(&self.prompt)),
            ("mode", Value::Number(self.mode as f64)),
            ("history", Value::Array(history)),
            ("quiet", Value::Bool(self.quiet)),
            (
                "root",
                self.place.root.as_deref().map_or(Value::Null, string),
            ),
            (
                "model",
                self.place.model.as_deref().map_or(Value::Null, string),
            ),
            (
                "effort",
                self.place.effort.as_deref().map_or(Value::Null, string),
            ),
        ])
    }
}

impl Engine<'_> {
    pub(crate) fn relay_asks(&self) {
        let relay = Relay {
            files: self.host.files,
            home: &self.host.home,
        };
        relay.serve(self.conversation, self.host.front);
    }

    pub(super) fn detach(&self, thread: Thread, prompt: &str) -> Result<String, String> {
        let mode = self.mode.load(Ordering::SeqCst);
        let job = self.launch(thread, prompt, mode, false)?;
        Ok(format!("Started {job}. {}", self.parts.prompts.detached))
    }

    pub(crate) fn chore(
        &self,
        agent: &str,
        label: &str,
        prompt: &str,
        mode: usize,
    ) -> Result<String, String> {
        let agent = self.helper(agent)?;
        let thread = runtime::held(self.threads).open(agent.name(), label);
        self.launch(thread, prompt, mode, true)
    }

    fn launch(
        &self,
        thread: Thread,
        prompt: &str,
        mode: usize,
        quiet: bool,
    ) -> Result<String, String> {
        let launcher = self.host.launcher.ok_or(NO_LAUNCHER)?;
        let id = thread.id;
        let task = Task {
            parent: self.conversation.to_string(),
            id: id.clone(),
            agent: thread.agent.to_string(),
            label: thread.label,
            prompt: prompt.to_string(),
            mode,
            history: thread.messages,
            quiet,
            place: thread.place,
        };
        let name = format!("{id}-{}", self.conversation);
        let path = task_path(&self.host.home, &name)?;
        self.host.files.write(&path, &task.value().to_json())?;
        let job = launcher.agent(&name).inspect_err(|_| {
            let _ = self.host.files.remove(&path);
        })?;
        Ok(format!("{id} in the background as {job}"))
    }
}
