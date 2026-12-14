use json::Value;
use sdk::ports::Files;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

#[derive(Clone, Default)]
pub struct Always {
    tools: Arc<Mutex<Vec<String>>>,
    relayed: Arc<OnceLock<String>>,
}

pub fn relayed_path(home: &str, task: &str) -> String {
    format!("{home}/agents/always/{task}.json")
}

fn listed(read: &str) -> Vec<String> {
    let parsed = json::parse(read).unwrap_or(Value::Null);
    let tools = parsed.as_array().unwrap_or_default();
    tools
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

pub fn remember_relayed(files: &dyn Files, path: &str, tool: &str) -> Result<(), String> {
    let mut tools = files
        .read(path)
        .map(|read| listed(&read))
        .unwrap_or_default();
    if !tools.iter().any(|known| known == tool) {
        tools.push(tool.to_string());
    }
    let tools = tools.into_iter().map(Value::String).collect();
    files.write(path, &Value::Array(tools).to_json())
}

impl Always {
    pub fn remember(&self, tool: &str) {
        let mut tools = self.tools.lock().unwrap_or_else(PoisonError::into_inner);
        if !tools.iter().any(|known| known == tool) {
            tools.push(tool.to_string());
        }
    }

    pub fn relay(&self, path: String) {
        let _ = self.relayed.set(path);
    }

    pub fn holds(&self, files: &dyn Files, tool: &str) -> bool {
        let tools = self.tools.lock().unwrap_or_else(PoisonError::into_inner);
        if tools.iter().any(|known| known == tool) {
            return true;
        }
        let Some(path) = self.relayed.get() else {
            return false;
        };
        let read = files.read(path).unwrap_or_default();
        listed(&read).iter().any(|known| known == tool)
    }
}

#[cfg(test)]
mod tests;
