use super::Chatgpt;
use builtin::ai_providers::jv::{Jv, Jx};
use builtin::ai_providers::support::{bearer, pair};
use builtin::ai_providers::wires::common::{chosen, tools_in_conversation, unoffered};
use builtin::ai_providers::wires::responses::cache_key;
use builtin::ai_providers::wires::{Hooks, Wire};
use builtin::obj;
use json::Value;
use sdk::{Config, Ctx, Model, Provider, Turn};

pub struct ChatgptHooks<'a, 'b> {
    pub ctx: &'a Ctx<'b>,
}

impl Hooks for ChatgptHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::Responses
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/responses".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Chatgpt.headers(self.ctx, config)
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
        let opening = self.ctx.settings.get("instructions");
        let before = body.text("instructions").to_string();
        body.set("instructions", format!("{opening}\n\n{before}").jx());
        body.set("text", obj! { "verbosity" => "medium" });
        body.remove("parallel_tool_calls");
        body.remove("tool_choice");
        if let Some(Value::Array(tools)) = body.field_mut("tools") {
            for tool in tools.iter_mut().filter(|tool| tool.is_object()) {
                tool.remove("strict");
            }
        }
        let asked = if effort == "max" { "xhigh" } else { effort };
        if unoffered(chosen(model, body), asked) {
            return Err(format!(
                "model {} does not support reasoning effort {asked}; pick one the model lists",
                body.text("model")
            ));
        }
        body.set("reasoning", obj! { "effort" => asked, "summary" => "auto" });
        Ok(())
    }

    fn bind(&self, config: &Config, mut body: Value) -> Value {
        if !config.keyed() || body.at("instructions").as_str().is_none() {
            return body;
        }
        let opening = format!("{}\n\n", self.ctx.settings.get("instructions"));
        let kept = body
            .text("instructions")
            .strip_prefix(&opening)
            .map(str::to_string);
        if let Some(kept) = kept {
            body.set("instructions", kept.jx());
        }
        body
    }

    fn turn_headers(&self, _model: Option<&Model>, body: &Value) -> Vec<(String, String)> {
        match body.at("prompt_cache_key").as_str() {
            Some(key) => vec![pair("session_id", key)],
            None => Vec::new(),
        }
    }

    fn web_search(&self, _model: &str) -> Option<Value> {
        Some(obj! { "type" => "web_search" })
    }

    fn in_conversation(&self, model: &str) -> bool {
        tools_in_conversation(model)
    }
}

pub fn headers(ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
    let settings = ctx.settings;
    let mut sent = vec![pair("accept", "text/event-stream")];
    if config.keyed() {
        sent.push(bearer(&config.api_key));
    } else if config.auth.is_some() {
        sent.extend([
            bearer(config.access_token()),
            pair("chatgpt-account-id", config.account()),
            pair("openai-beta", "responses=experimental"),
            pair("originator", settings.get("originator")),
            pair("version", settings.get("version")),
            pair("user-agent", settings.get("user_agent")),
        ]);
    }
    sent
}

#[cfg(test)]
mod tests;
