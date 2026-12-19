use super::Grok;
use super::catalog::{dials, known};
use crate::jv::Jv;
use crate::obj;
use crate::support::nearest;
use crate::wires::common::chosen;
use crate::wires::responses::cache_key;
use crate::wires::{Hooks, Wire};
use json::Value;
use sdk::{Config, Ctx, Model, Provider, Turn};

pub struct GrokHooks<'a, 'b> {
    pub ctx: &'a Ctx<'b>,
}

impl Hooks for GrokHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::Responses
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/responses".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Grok.headers(self.ctx, config)
    }

    fn shape(
        &self,
        model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        turn: &Turn,
    ) -> Result<(), String> {
        cache_key(
            body,
            turn.intent
                .as_ref()
                .and_then(|intent| intent.key.as_deref()),
        );
        let name = body.text("model").to_string();
        let offered = chosen(model, body)
            .filter(|caps| caps.reasoning)
            .map(|caps| caps.reasoning_levels.clone())
            .unwrap_or_default();
        if offered.is_empty() && !dials(&name) {
            body.remove("reasoning");
            return Ok(());
        }
        let levels = if offered.is_empty() {
            known(&name)
        } else {
            offered
        };
        body.set("reasoning", obj! { "effort" => nearest(&levels, effort) });
        Ok(())
    }

    fn web_search(&self, _model: &str) -> Option<Value> {
        Some(obj! { "type" => "web_search" })
    }
}

#[cfg(test)]
mod tests;
