use builtin::ai_providers::wires::{Hooks, Wire};
use json::Value;
use sdk::{Config, Model};

pub struct ChatHooks;

impl Hooks for ChatHooks {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::Chat
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/chat/completions".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        super::headers(config)
    }
}

#[cfg(test)]
mod tests;
