use super::catalog::pick_effort;
use super::{ID, Kiro};
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::{bearer, pair, regional};
use builtin::ai_providers::wires::{Hooks, Wire};
use builtin::obj;
use json::Value;
use sdk::{Cache, Config, Ctx, Model, Provider, Turn};

pub fn region_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub fn region(ctx: &Ctx, arn: &str) -> String {
    let found = arn.split(':').nth(3).unwrap_or("");
    if region_name(found) {
        found.to_string()
    } else {
        ctx.settings.get("region").to_string()
    }
}

pub fn runtime(ctx: &Ctx, arn: &str) -> String {
    regional(ctx.settings.get("runtime_url"), &region(ctx, arn))
}

pub fn management(ctx: &Ctx, arn: &str) -> String {
    regional(ctx.settings.get("management_url"), &region(ctx, arn))
}

pub fn signed(ctx: &Ctx, token: &str, target: &str) -> Vec<(String, String)> {
    let agent = if target.starts_with("AmazonCodeWhispererStreamingService.") {
        ctx.settings.get("user_agent_streaming")
    } else {
        ctx.settings.get("user_agent_runtime")
    };
    vec![
        bearer(token),
        pair("content-type", "application/x-amz-json-1.0"),
        pair("x-amz-target", target),
        pair("user-agent", agent),
        pair("x-amz-user-agent", agent),
    ]
}

fn strip(message: &mut Value, ctx: &Ctx) {
    let Some(input) = message.field_mut("userInputMessage") else {
        return;
    };
    let Some(id) = input.at("modelId").as_str().map(str::to_string) else {
        return;
    };
    let prefix = format!("{ID}:");
    let bare = id.strip_prefix(&prefix).unwrap_or(&id).to_string();
    input.set("modelId", Value::String(bare));
    input.set(
        "origin",
        Value::String(ctx.settings.get("origin").to_string()),
    );
}

fn cache_points(state: &mut Value, kind: &str) {
    let mark = obj! { "type" => kind };
    let current = state.field_mut("currentMessage");
    let Some(input) = current.and_then(|current| current.field_mut("userInputMessage")) else {
        return;
    };
    let context = input.field_mut("userInputMessageContext");
    if let Some(Value::Array(tools)) = context.and_then(|context| context.field_mut("tools")) {
        tools.push(obj! { "cachePoint" => mark.clone() });
    }
    input.set("cachePoint", mark);
}

pub struct KiroHooks<'a, 'b> {
    pub ctx: &'a Ctx<'b>,
}

impl Hooks for KiroHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::EventStream
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Kiro.headers(self.ctx, config)
    }

    fn shape(
        &self,
        model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        turn: &Turn,
    ) -> Result<(), String> {
        let kind = self.ctx.settings.get("cache_point");
        let marked = turn.cache() != Cache::None && !kind.is_empty();
        if let Some(state) = body.field_mut("conversationState") {
            if marked {
                cache_points(state, kind);
            }
            if let Some(current) = state.field_mut("currentMessage") {
                strip(current, self.ctx);
            }
            if let Some(Value::Array(history)) = state.field_mut("history") {
                history.iter_mut().for_each(|each| strip(each, self.ctx));
            }
        }
        body.remove("output_config");
        pick_effort(model, body, effort);
        Ok(())
    }

    fn bind(&self, config: &Config, mut body: Value) -> Value {
        if config.auth.is_some() {
            body.set("profileArn", Value::String(config.account().to_string()));
        }
        body
    }
}

#[cfg(test)]
mod tests;
