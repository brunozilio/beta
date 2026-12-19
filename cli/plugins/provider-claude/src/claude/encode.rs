use super::Claude;
use builtin::ai_providers::jv::{Jv, Jx};
use builtin::ai_providers::support::{bearer, cache_ttl, pair};
use builtin::ai_providers::wires::common::{chosen, output_limit, unoffered};
use builtin::ai_providers::wires::messages::cache_marks;
use builtin::ai_providers::wires::{Hooks, Wire};
use builtin::obj;
use json::Value;
use sdk::{Config, Ctx, Model, Provider, Turn};

const IDENTITY: &str = "You are Claude Code, Anthropic's official CLI for Claude.";

const FILTERING_SEARCH: [&str; 8] = [
    "fable",
    "mythos",
    "opus-5",
    "opus-4-8",
    "opus-4-7",
    "opus-4-6",
    "sonnet-5",
    "sonnet-4-6",
];

pub fn adaptive(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("claude-") else {
        return false;
    };
    let Some((family, version)) = rest.split_once('-') else {
        return false;
    };
    let digit_then_end = |text: &str, from: u8, to: u8| {
        let mut chars = text.bytes();
        chars
            .next()
            .is_some_and(|first| (from..=to).contains(&first))
            && matches!(text.as_bytes().get(1), None | Some(b'-'))
    };
    match family {
        "opus" | "sonnet" if version.starts_with("4-") => digit_then_end(&version[2..], b'6', b'9'),
        "opus" | "sonnet" | "haiku" => digit_then_end(version, b'5', b'9'),
        _ => false,
    }
}

fn search_tool(name: &str) -> Value {
    let filtering = FILTERING_SEARCH.iter().any(|family| name.contains(family));
    let kind = if filtering {
        "web_search_20260209"
    } else {
        "web_search_20250305"
    };
    obj! { "type" => kind, "name" => "web_search" }
}

fn thinking(body: &mut Value, model: Option<&Model>, effort: &str) -> Result<(), String> {
    let caps = chosen(model, body);
    let name = body.text("model").to_string();
    let thinks = adaptive(&name) || caps.is_some_and(|caps| caps.adaptive_thinking);
    if !thinks && !name.starts_with("claude-opus-4-5") {
        return Ok(());
    }
    if unoffered(caps, effort) {
        return Err(format!(
            "model {name} does not support effort {effort}; pick one the model lists"
        ));
    }
    body.set("output_config", obj! { "effort" => effort });
    if thinks {
        body.set(
            "thinking",
            obj! { "type" => "adaptive", "display" => "summarized" },
        );
    }
    Ok(())
}

pub struct ClaudeHooks<'a, 'b> {
    pub ctx: &'a Ctx<'b>,
}

impl Hooks for ClaudeHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::Messages
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/messages".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Claude.headers(self.ctx, config)
    }

    fn shape(
        &self,
        model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        turn: &Turn,
    ) -> Result<(), String> {
        let mut system = vec![obj! { "type" => "text", "text" => IDENTITY }];
        system.extend(body.list("system").iter().cloned());
        body.set("system", Value::Array(system));
        let settings = self.ctx.settings;
        let mark = cache_ttl(
            turn,
            settings.get("cache_long"),
            settings.get("cache_short"),
        )
        .map(|ttl| obj! { "type" => "ephemeral", "ttl" => ttl });
        cache_marks(body, mark.as_ref());
        body.set("max_tokens", output_limit(model, body).jx());
        body.remove("thinking");
        body.remove("output_config");
        thinking(body, model, effort)
    }

    fn bind(&self, config: &Config, mut body: Value) -> Value {
        if !config.keyed() || body.at("system").as_array().is_none() {
            return body;
        }
        let kept: Vec<Value> = body
            .list("system")
            .iter()
            .filter(|block| block.text("text") != IDENTITY)
            .cloned()
            .collect();
        if kept.is_empty() {
            body.remove("system");
        } else {
            body.set("system", Value::Array(kept));
        }
        body
    }

    fn web_search(&self, model: &str) -> Option<Value> {
        Some(search_tool(model))
    }
}

pub fn headers(ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
    let settings = ctx.settings;
    let mut sent = vec![pair("accept", "text/event-stream")];
    if config.keyed() {
        sent.push(bearer(&config.api_key));
        sent.push(pair("anthropic-version", settings.get("api_version")));
        if !config.account().is_empty() {
            sent.push(pair("anthropic-workspace-id", config.account()));
        }
    } else if config.auth.is_some() {
        sent.extend([
            bearer(config.access_token()),
            pair(
                "anthropic-version",
                settings.get("subscription_api_version"),
            ),
            pair("anthropic-beta", settings.get("anthropic_beta")),
            pair("anthropic-dangerous-direct-browser-access", "true"),
            pair("anthropic-client-platform", settings.get("client_platform")),
            pair("anthropic-client-version", settings.get("client_version")),
            pair("x-app", "cli"),
            pair("user-agent", settings.get("user_agent")),
        ]);
    }
    sent
}

#[cfg(test)]
mod tests;
