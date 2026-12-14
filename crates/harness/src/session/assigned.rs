use super::Session;
use json::Value;
use sdk::{Front, Message};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Assignment {
    pub thread: String,
    pub agent: String,
    pub label: String,
    pub prompt: String,
    pub history: Vec<Message>,
    pub root: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

impl Session<'_> {
    pub fn assign(&mut self, front: &dyn Front, assignment: Assignment) -> Result<String, String> {
        let done = self.with_engine(|engine| engine.alone(front, assignment));
        done.map_err(|refusal| refusal.message)?
    }

    pub fn set_metadata(&self, metadata: Value) {
        *runtime::held(&self.hooked.metadata) = metadata;
    }

    pub fn set_task(&self, task: Option<&str>) {
        *runtime::held(&self.hooked.task) = task.map(str::to_string);
    }
}
