use super::{Antigravity, LEVELS};
use builtin::ai_providers::jv::{Jv, Jx};
use builtin::ai_providers::support::oauth::component;
use builtin::ai_providers::support::{bearer, pair};
use builtin::ai_providers::wires::cloud_code::is_server_tool;
use builtin::ai_providers::wires::common::WEB_SEARCH;
use builtin::ai_providers::wires::{Hooks, Wire};
use builtin::obj;
use json::Value;
use sdk::{Config, Ctx, Model, Provider, Turn};

const CLAUDE_ROOM: u64 = 8192;
const PATH: &str = "/v1internal:streamGenerateContent?alt=sse";

pub fn user_agent(ctx: &Ctx) -> String {
    let os = if ctx.platform.os == "macos" {
        "darwin"
    } else {
        ctx.platform.os.as_str()
    };
    let arch = match ctx.platform.arch.as_str() {
        "aarch64" => "arm64",
        "x86_64" => "amd64",
        other => other,
    };
    format!(
        "antigravity/hub/{} (aidev_client; os_type={os}; arch={arch})",
        ctx.settings.get("version")
    )
}

pub fn signed(ctx: &Ctx, token: &str) -> Vec<(String, String)> {
    vec![
        bearer(token),
        pair("content-type", "application/json"),
        pair("accept", "text/event-stream"),
        pair("user-agent", &user_agent(ctx)),
    ]
}

pub fn key_headers(config: &Config) -> Vec<(String, String)> {
    vec![
        pair("x-goog-api-key", &config.api_key),
        pair("content-type", "application/json"),
        pair("accept", "text/event-stream"),
    ]
}

fn model_name(body: &Value) -> String {
    let name = body.text("model");
    name.rsplit(':').next().unwrap_or(name).to_string()
}

fn family(name: &str) -> &'static str {
    if name.contains("claude") {
        "claude"
    } else if name.starts_with("gemini-2") {
        "budget"
    } else if name.starts_with("gemini-") {
        "levels"
    } else {
        "other"
    }
}

fn suffix_of(name: &str) -> Option<&'static str> {
    LEVELS
        .iter()
        .find(|tier| name.ends_with(&format!("-{tier}")))
        .copied()
}

fn budget(name: &str, level: &str) -> u64 {
    let (low, medium, high) = if name.starts_with("gemini-2.5-flash") {
        (6144, 12_288, 24_576)
    } else if name.contains("claude") || name.starts_with("gemini-2.5-pro") {
        (8192, 16_384, 32_768)
    } else {
        (4096, 8192, 16_384)
    };
    match level {
        "minimal" | "low" => low,
        "medium" => medium,
        _ => high,
    }
}

fn thinking(name: &str, level: &str, most: &mut u64) -> Option<Value> {
    let tiered = suffix_of(name).is_some();
    match family(name) {
        "claude" => {
            if !name.contains("thinking") && !tiered {
                return None;
            }
            let room = budget(name, level);
            if *most <= room {
                *most = room + CLAUDE_ROOM;
            }
            Some(obj! { "include_thoughts" => true, "thinking_budget" => room })
        }
        "levels" if tiered => Some(obj! { "includeThoughts" => true }),
        "levels" => Some(obj! {
            "includeThoughts" => true,
            "thinkingLevel" => if level == "high" { "high" } else { "low" },
        }),
        "budget" => {
            Some(obj! { "includeThoughts" => true, "thinkingBudget" => budget(name, level) })
        }
        _ => None,
    }
}

fn shape(body: &mut Value, effort: &str) {
    let mut inner = body.at("request").clone();
    if !inner.is_object() {
        inner = Value::Object(Vec::new());
    }
    let name = model_name(body);
    let mut most = inner
        .at("generationConfig")
        .number("maxOutputTokens")
        .filter(|n| *n >= 0.0)
        .map_or(0, |n| n as u64);
    let thought = thinking(&name, suffix_of(&name).unwrap_or(effort), &mut most);
    let mut generation = obj! { "maxOutputTokens" => most };
    if let Some(thought) = thought {
        generation.set("thinkingConfig", thought);
    }
    inner.set("generationConfig", generation);
    if family(&name) == "claude" && inner.at("tools") != &Value::Null {
        inner.set(
            "toolConfig",
            obj! { "functionCallingConfig" => obj! { "mode" => "VALIDATED" } },
        );
    }
    body.set("request", inner);
    body.set("userAgent", "antigravity".jx());
    body.set("requestType", "agent".jx());
    let id = format!("agent-{}", body.text("requestId"));
    body.set("requestId", id.jx());
}

fn without_server_tools(inner: &mut Value) {
    let kept: Vec<Value> = inner
        .list("contents")
        .iter()
        .map(|content| {
            let parts: Vec<Value> = content
                .list("parts")
                .iter()
                .filter(|part| !is_server_tool(part))
                .cloned()
                .collect();
            let mut next = content.clone();
            next.set("parts", Value::Array(parts));
            next
        })
        .filter(|content| !content.list("parts").is_empty())
        .collect();
    inner.set("contents", Value::Array(kept));
}

fn grounded(name: &str, inner: &mut Value, allowed: bool) {
    let combines = family(name) == "levels";
    let declared: Vec<Value> = inner
        .at("tools")
        .as_list()
        .first()
        .map(|first| first.list("functionDeclarations").to_vec())
        .unwrap_or_default();
    let others: Vec<Value> = declared
        .iter()
        .filter(|tool| tool.text("name") != WEB_SEARCH)
        .cloned()
        .collect();
    let searches = allowed
        && others.len() < declared.len()
        && (combines || (family(name) == "budget" && others.is_empty()));
    if searches {
        let mut tools = vec![obj! { "googleSearch" => Value::Object(Vec::new()) }];
        if !others.is_empty() {
            tools.push(obj! { "functionDeclarations" => others });
        }
        inner.set("tools", Value::Array(tools));
    }
    if !combines || !allowed {
        without_server_tools(inner);
        return;
    }
    let circulates = inner
        .list("contents")
        .iter()
        .any(|content| content.list("parts").iter().any(is_server_tool));
    if searches || circulates {
        let mut config = match inner.at("toolConfig") {
            found if found.is_object() => found.clone(),
            _ => Value::Object(Vec::new()),
        };
        config.set("includeServerSideToolInvocations", true.jx());
        inner.set("toolConfig", config);
    }
}

pub struct AntigravityHooks<'a, 'b> {
    pub ctx: &'a Ctx<'b>,
}

impl Hooks for AntigravityHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::CloudCode
    }

    fn path(&self, config: &Config, _model: Option<&Model>, body: &Value) -> String {
        if config.keyed() {
            format!(
                "/models/{}:streamGenerateContent?alt=sse",
                component(&model_name(body))
            )
        } else {
            PATH.to_string()
        }
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Antigravity.headers(self.ctx, config)
    }

    fn shape(
        &self,
        _model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        _turn: &Turn,
    ) -> Result<(), String> {
        shape(body, effort);
        Ok(())
    }

    fn bind(&self, config: &Config, mut body: Value) -> Value {
        let mut inner = body.at("request").clone();
        if !config.keyed() {
            without_server_tools(&mut inner);
            body.set("request", inner);
            body.set("project", config.account().jx());
            return body;
        }
        inner.remove("sessionId");
        let allowed = self.ctx.settings.get("web_search") == "google";
        grounded(&model_name(&body), &mut inner, allowed);
        inner
    }
}

#[cfg(test)]
mod tests;
