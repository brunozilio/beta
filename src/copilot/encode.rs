use super::Copilot;
use builtin::ai_providers::jv::{Jv, Jx};
use builtin::ai_providers::support::{EFFORTS, bearer, effort_index, nearest, pair};
use builtin::ai_providers::wires::messages::cache_marks;
use builtin::ai_providers::wires::responses::cache_key;
use builtin::ai_providers::wires::{Hooks, Wire};
use builtin::obj;
use json::Value;
use sdk::{Capabilities, Config, Ctx, Model, Provider, Turn};

const BUDGET_FLOOR: u64 = 1024;
const RESPONSES: [&str; 2] = ["gpt-5", "gpt-6"];

fn wire_of(model: Option<&Model>) -> Wire {
    let id = model.map(Model::bare_id).unwrap_or_default();
    if id.starts_with("claude-") {
        Wire::Messages
    } else if RESPONSES.iter().any(|family| id.starts_with(family)) || id.contains("codex") {
        Wire::Responses
    } else {
        Wire::Chat
    }
}

fn level(levels: &[String], effort: &str) -> String {
    if levels.is_empty() {
        return EFFORTS[effort_index(effort).unwrap_or(1).min(2)].to_string();
    }
    nearest(levels, effort)
}

fn budget(effort: &str) -> u64 {
    match effort {
        "low" => BUDGET_FLOOR,
        "medium" => BUDGET_FLOOR * 2,
        "xhigh" | "max" => 32_000,
        _ => BUDGET_FLOOR * 4,
    }
}

fn limit(caps: &Capabilities, asked: Option<f64>, fallback: u64) -> u64 {
    let most = caps.max_output_tokens.unwrap_or(fallback);
    asked.map_or(most, |asked| (asked.max(0.0) as u64).min(most))
}

fn messages_shape(body: &mut Value, caps: &Capabilities, effort: &str) {
    let max = limit(caps, body.number("max_tokens"), 8192);
    body.set("max_tokens", max.jx());
    body.remove("output_config");
    body.remove("thinking");
    let levels = &caps.reasoning_levels;
    if caps.adaptive_thinking || !levels.is_empty() {
        body.set(
            "thinking",
            obj! { "type" => "adaptive", "display" => "summarized" },
        );
        let chosen = if levels.is_empty() {
            effort.to_string()
        } else {
            level(levels, effort)
        };
        body.set("output_config", obj! { "effort" => chosen });
    } else if caps.reasoning {
        let most = max.max(BUDGET_FLOOR + 1);
        body.set("max_tokens", most.jx());
        let tokens = budget(effort).max(BUDGET_FLOOR).min(most - 1);
        body.set(
            "thinking",
            obj! { "type" => "enabled", "budget_tokens" => tokens },
        );
    }
}

fn responses_shape(body: &mut Value, caps: &Capabilities, effort: &str, turn: &Turn) {
    cache_key(
        body,
        turn.intent
            .as_ref()
            .and_then(|intent| intent.key.as_deref()),
    );
    if caps.reasoning || !caps.reasoning_levels.is_empty() {
        let chosen = level(&caps.reasoning_levels, effort);
        body.set(
            "reasoning",
            obj! { "effort" => chosen, "summary" => "auto" },
        );
    } else {
        body.remove("reasoning");
        body.remove("include");
    }
}

fn started_by_user(body: &Value) -> bool {
    let list = match body.at("messages").as_array() {
        Some(messages) => messages,
        None => body.list("input"),
    };
    let mut user = false;
    for item in list.iter().rev() {
        let (role, kind) = (item.text("role"), item.text("type"));
        if role == "assistant" || kind == "function_call" || kind == "reasoning" {
            break;
        }
        let answered = item
            .list("content")
            .iter()
            .any(|block| block.text("type") == "tool_result");
        if role == "tool" || kind == "function_call_output" || answered {
            return false;
        }
        user |= role == "user";
    }
    user
}

fn has_image(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(has_image),
        Value::Object(fields) => {
            ["image", "image_url", "input_image"].contains(&value.text("type"))
                || fields.iter().any(|(_, each)| has_image(each))
        }
        _ => false,
    }
}

pub struct CopilotHooks<'a, 'b> {
    pub ctx: &'a Ctx<'b>,
}

impl Hooks for CopilotHooks<'_, '_> {
    fn wire(&self, model: Option<&Model>) -> Wire {
        wire_of(model)
    }

    fn path(&self, _config: &Config, model: Option<&Model>, _body: &Value) -> String {
        match wire_of(model) {
            Wire::Messages => "/v1/messages",
            Wire::Responses => "/responses",
            _ => "/chat/completions",
        }
        .to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Copilot.headers(self.ctx, config)
    }

    fn shape(
        &self,
        model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        turn: &Turn,
    ) -> Result<(), String> {
        let caps = model
            .and_then(|found| found.capabilities.clone())
            .unwrap_or_default();
        match wire_of(model) {
            Wire::Chat => body.set(
                "max_tokens",
                limit(&caps, body.number("max_tokens"), 16_384).jx(),
            ),
            Wire::Responses => responses_shape(body, &caps, effort, turn),
            _ => {
                messages_shape(body, &caps, effort);
                let mark =
                    (turn.cache() != sdk::Cache::None).then(|| obj! { "type" => "ephemeral" });
                cache_marks(body, mark.as_ref());
            }
        }
        Ok(())
    }

    fn turn_headers(&self, model: Option<&Model>, body: &Value) -> Vec<(String, String)> {
        let by_user = started_by_user(body);
        let mut sent = vec![
            pair("x-initiator", if by_user { "user" } else { "agent" }),
            pair(
                "x-interaction-type",
                if by_user {
                    "conversation-user"
                } else {
                    "conversation-agent"
                },
            ),
        ];
        if has_image(body) {
            sent.push(pair("copilot-vision-request", "true"));
        }
        if wire_of(model) == Wire::Messages {
            sent.push(pair("anthropic-version", "2023-06-01"));
        }
        sent
    }
}

pub fn user_agent(ctx: &Ctx) -> String {
    format!(
        "copilot/{} ({}) term/unknown",
        ctx.settings.get("version"),
        ctx.platform.os
    )
}

pub fn headers(ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
    let mut sent = vec![pair("accept", "text/event-stream")];
    if config.auth.is_some() {
        let settings = ctx.settings;
        sent.extend([
            bearer(config.access_token()),
            pair("copilot-integration-id", settings.get("integration")),
            pair(
                "editor-version",
                &format!("copilot/{}", settings.get("version")),
            ),
            pair("user-agent", &user_agent(ctx)),
            pair("openai-intent", "conversation-agent"),
            pair("x-github-api-version", settings.get("api_version")),
        ]);
    }
    sent
}

#[cfg(test)]
mod tests;
