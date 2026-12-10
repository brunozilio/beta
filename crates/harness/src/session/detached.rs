use super::Session;
use crate::engine::{Task, task_path};
use crate::mail::Letter;
use std::sync::atomic::Ordering;

impl Session<'_> {
    pub fn detached(&mut self, name: &str) -> Result<(), String> {
        let path = task_path(&self.host.home, name)?;
        let read = self.host.files.read(&path)?;
        let _ = self.host.files.remove(&path);
        let value = json::parse(&read)
            .map_err(|problem| format!("the task file is not JSON: {problem}"))?;
        let task = Task::read(&value);
        if task.mode < self.parts.modes.len() {
            self.mode.store(task.mode, Ordering::SeqCst);
        }
        let done = self
            .with_engine(|engine| engine.alone(&task.id, &task.agent, &task.label, &task.prompt));
        let report = match done {
            Ok(Ok(said)) => said,
            Ok(Err(problem)) => format!("It failed: {problem}"),
            Err(refusal) => format!("It failed: {}", refusal.message),
        };
        let letter = Letter {
            from: self.id.clone(),
            text: format!(
                "{}\n\n[{}: {}]\n\n{report}",
                self.parts.prompts.detached_report, task.id, task.label
            ),
        };
        let name = format!("{}-{}", task.id, self.host.clock.now_ms());
        self.mail().send(&letter, &task.parent, &name)
    }
}
