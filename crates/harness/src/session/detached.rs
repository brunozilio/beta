use super::Session;
use super::relayed::Relayed;
use crate::engine::{Task, task_path};
use crate::mail::Letter;
use crate::relay::Asker;
use std::sync::atomic::AtomicUsize;

impl Session<'_> {
    pub fn detached(
        &mut self,
        name: &str,
        folders: impl FnOnce(&str) -> Vec<String>,
        told: impl FnOnce(&[String]) -> String,
    ) -> Result<(), String> {
        let path = task_path(&self.host.home, name)?;
        let read = self.host.files.read(&path)?;
        let _ = self.host.files.remove(&path);
        let value = json::parse(&read)
            .map_err(|problem| format!("the task file is not JSON: {problem}"))?;
        let mut task = Task::read(&value)?;
        let parent = task.parent.clone();
        let inherited = self.recall_folders(folders(&parent));
        if !inherited.is_empty() {
            task.prompt = format!("{}\n\n{}", task.prompt, told(&inherited));
        }
        if let json::Value::Object(_) = task.metadata {
            let metadata = std::mem::replace(&mut task.metadata, json::Value::Null);
            *runtime::held(&self.hooked.metadata) = metadata;
        }
        let (parent, id, label) = (task.parent.clone(), task.id.clone(), task.label.clone());
        let quiet = task.quiet;
        let host = self.host;
        let front = Relayed {
            outer: host.front,
            relay: self.relay(),
            mail: self.mail(),
            feed: crate::feed::Feed {
                files: host.files,
                home: &host.home,
            },
            clock: host.clock,
            parent: &parent,
            task: name,
            asker: Asker {
                id: &id,
                label: &label,
            },
            asked: AtomicUsize::new(0),
        };
        let done = self.with_engine(|engine| engine.alone(&front, task));
        let report = match done {
            Ok(Ok(said)) => said,
            Ok(Err(problem)) => format!("It failed: {problem}"),
            Err(refusal) => format!("It failed: {}", refusal.message),
        };
        if quiet {
            return Ok(());
        }
        let letter = Letter {
            from: self.id.clone(),
            text: format!(
                "{}\n\n[{id}: {label}]\n\n{report}",
                crate::notes::DETACHED_REPORT
            ),
            outside: false,
        };
        let name = format!("{id}-{}", self.host.clock.now_ms());
        self.mail().send(&letter, &parent, &name).map(|_| ())
    }

    pub fn chore(
        &mut self,
        agent: &str,
        label: &str,
        prompt: &str,
        metadata: json::Value,
    ) -> Result<String, String> {
        let launched = self.with_engine(|engine| engine.chore(agent, label, prompt, metadata));
        launched.map_err(|refusal| refusal.message)?
    }

    pub fn task_metadata(&self, name: &str) -> Result<json::Value, String> {
        let path = task_path(&self.host.home, name)?;
        let value = json::parse(&self.host.files.read(&path)?)
            .map_err(|problem| format!("the task file is not JSON: {problem}"))?;
        Ok(value.get("metadata").cloned().unwrap_or(json::Value::Null))
    }

    pub fn relay_asks(&self) -> usize {
        self.relay().serve(&self.id, self.host.front)
    }
}
