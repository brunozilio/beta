use json::Value;
use sdk::Show;
use std::sync::{Mutex, MutexGuard, PoisonError};

const JOB: &str = "bg_";

#[derive(Default)]
pub struct Names(Mutex<Vec<(String, String)>>);

impl Names {
    fn held(&self) -> MutexGuard<'_, Vec<(String, String)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn of(&self, job: &str) -> Option<String> {
        let names = self.held();
        let found = names.iter().rfind(|(id, _)| id == job);
        found.map(|(_, name)| name.clone())
    }

    fn called(&self, (id, name): (&str, &str), args: &Value) {
        let field = match name {
            "Monitor" => "description",
            "WorkflowRun" => "workflow",
            _ => return,
        };
        let given = args.get(field).and_then(Value::as_str).unwrap_or(name);
        self.held().push((id.to_string(), given.to_string()));
    }

    fn answered(&self, id: &str, said: &str) {
        let mut names = self.held();
        let Some(found) = names.iter_mut().find(|(call, _)| call == id) else {
            return;
        };
        let mut words = said.split(|each: char| !each.is_alphanumeric() && each != '_');
        if let Some(job) = words.find(|word| word.starts_with(JOB)) {
            found.0 = job.to_string();
        }
    }

    pub fn show(&self, show: &Show) {
        match show {
            Show::Call { id, name, args, .. } => self.called((id, name), args),
            Show::Result { id, text, .. } => self.answered(id, text),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
