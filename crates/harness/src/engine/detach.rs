use super::Engine;
use crate::codec::{object, string, text};
use crate::log::valid;
use json::Value;
use runtime::held;
use sdk::Agent;
use std::sync::atomic::Ordering;

const NO_LAUNCHER: &str =
    "this program cannot start background agents here; run the agent without background";
const NO_FORK: &str = "an agent that inherits the conversation cannot run in the background; run it without background";
const NOT_A_TASK: &str = "the background task name is not valid; start the agent again";

pub struct Task {
    pub parent: String,
    pub id: String,
    pub agent: String,
    pub label: String,
    pub prompt: String,
    pub mode: usize,
}

pub fn task_path(home: &str, name: &str) -> Result<String, String> {
    if !valid(name) {
        return Err(NOT_A_TASK.to_string());
    }
    Ok(format!("{home}/agents/tasks/{name}.json"))
}

impl Task {
    pub fn read(value: &Value) -> Task {
        let mode = value.get("mode").and_then(Value::as_f64).unwrap_or(0.0);
        Task {
            parent: text(value, "parent").to_string(),
            id: text(value, "id").to_string(),
            agent: text(value, "agent").to_string(),
            label: text(value, "label").to_string(),
            prompt: text(value, "prompt").to_string(),
            mode: mode as usize,
        }
    }

    fn value(&self) -> Value {
        object(vec![
            ("parent", string(&self.parent)),
            ("id", string(&self.id)),
            ("agent", string(&self.agent)),
            ("label", string(&self.label)),
            ("prompt", string(&self.prompt)),
            ("mode", Value::Number(self.mode as f64)),
        ])
    }
}

impl Engine<'_> {
    pub(super) fn detach(
        &self,
        agent: &dyn Agent,
        label: &str,
        prompt: &str,
    ) -> Result<String, String> {
        let launcher = self.host.launcher.ok_or(NO_LAUNCHER)?;
        if agent.inherits() {
            return Err(NO_FORK.to_string());
        }
        let id = held(self.threads).open(agent.name(), label).id;
        let task = Task {
            parent: self.conversation.to_string(),
            id: id.clone(),
            agent: agent.name().to_string(),
            label: label.to_string(),
            prompt: prompt.to_string(),
            mode: self.mode.load(Ordering::SeqCst),
        };
        let name = format!("{id}-{}", self.conversation);
        let path = task_path(&self.host.home, &name)?;
        self.host.files.write(&path, &task.value().to_json())?;
        let job = launcher.agent(&name).inspect_err(|_| {
            let _ = self.host.files.remove(&path);
        })?;
        Ok(format!(
            "Started {id} in the background as {job}. {}",
            self.parts.prompts.detached
        ))
    }
}
