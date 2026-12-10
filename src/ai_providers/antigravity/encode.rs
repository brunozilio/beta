use super::{Antigravity, TIERS};
use crate::ai_providers::jv::{Jv, Jx};
use crate::ai_providers::support::oauth::component;
use crate::ai_providers::support::{bearer, pair};
use crate::ai_providers::wires::cloud_code::is_server_tool;
use crate::ai_providers::wires::common::WEB_SEARCH;
use crate::ai_providers::wires::{Hooks, Wire};
use crate::obj;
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
    TIERS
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
mod tests {
    use crate::ai_providers::antigravity::testing::{env, signed_in};
    use crate::ai_providers::antigravity::{Antigravity, ID};
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::support::host::{
        Env, FakeHost, encode, header, keyed, model_of, turn_of,
    };
    use json::Value;
    use sdk::{Config, Provider, Turn};

    fn read() -> sdk::ToolSpec {
        sdk::ToolSpec {
            name: "Read".to_string(),
            description: "Reads".to_string(),
            schema: json::parse(
                r#"{"type":"object","properties":{"file_path":{"type":"string"}}}"#,
            )
            .unwrap_or(Value::Null),
        }
    }

    fn canon(value: &Value) -> Value {
        match value {
            Value::Object(fields) => {
                let mut sorted: Vec<(String, Value)> = fields
                    .iter()
                    .map(|(key, each)| (key.clone(), canon(each)))
                    .collect();
                sorted.sort_by(|a, b| a.0.cmp(&b.0));
                Value::Object(sorted)
            }
            Value::Array(items) => Value::Array(items.iter().map(canon).collect()),
            other => other.clone(),
        }
    }

    fn turn(model: &str, effort: &str, tools: bool, most: u64) -> Turn {
        Turn {
            tools: if tools { vec![read()] } else { Vec::new() },
            max_tokens: most,
            conversation: "SESSION".to_string(),
            ..turn_of(model, effort)
        }
    }

    fn account_config() -> Config {
        let mut config = signed_in();
        if let Some(auth) = config.auth.as_mut() {
            auth.account_id = "account-1".to_string();
        }
        config
    }

    fn sent_at_most(model: &str, effort: &str, tools: bool, most: u64) -> Value {
        let mut body = encode(
            &Antigravity,
            &env(),
            &turn(model, effort, tools, most),
            None,
            &account_config(),
        )
        .map(|request| request.body)
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            body.text("requestId"),
            "agent-00000000-0000-4000-8000-0000000000aa"
        );
        body.set("requestId", Value::String("agent-ID".to_string()));
        body
    }

    const WIRE: [(&str, &str, bool, &str); 10] = [
        (
            "claude-opus-5-5-high",
            "medium",
            true,
            r#"{"model":"claude-opus-5-5-high","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"include_thoughts":true,"thinking_budget":32768}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"},"toolConfig":{"functionCallingConfig":{"mode":"VALIDATED"}},"tools":[{"functionDeclarations":[{"description":"Reads","name":"Read","parametersJsonSchema":{"properties":{"file_path":{"type":"string"}},"type":"object"}}]}]},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "claude-sonnet-5-5-thinking",
            "low",
            false,
            r#"{"model":"claude-sonnet-5-5-thinking","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"include_thoughts":true,"thinking_budget":8192}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "claude-sonnet-5-5",
            "high",
            true,
            r#"{"model":"claude-sonnet-5-5","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"},"toolConfig":{"functionCallingConfig":{"mode":"VALIDATED"}},"tools":[{"functionDeclarations":[{"description":"Reads","name":"Read","parametersJsonSchema":{"properties":{"file_path":{"type":"string"}},"type":"object"}}]}]},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-3.8-flash-high",
            "medium",
            true,
            r#"{"model":"gemini-3.8-flash-high","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"},"tools":[{"functionDeclarations":[{"description":"Reads","name":"Read","parametersJsonSchema":{"properties":{"file_path":{"type":"string"}},"type":"object"}}]}]},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-4-argon",
            "low",
            false,
            r#"{"model":"gemini-4-argon","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true,"thinkingLevel":"low"}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-4-argon",
            "max",
            false,
            r#"{"model":"gemini-4-argon","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true,"thinkingLevel":"high"}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-2.5-flash",
            "medium",
            false,
            r#"{"model":"gemini-2.5-flash","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true,"thinkingBudget":12288}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-2.5-pro",
            "xhigh",
            false,
            r#"{"model":"gemini-2.5-pro","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true,"thinkingBudget":32768}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-2.0-lite-minimal",
            "high",
            false,
            r#"{"model":"gemini-2.0-lite-minimal","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true,"thinkingBudget":4096}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gpt-oss-120b-medium",
            "high",
            true,
            r#"{"model":"gpt-oss-120b-medium","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"},"tools":[{"functionDeclarations":[{"description":"Reads","name":"Read","parametersJsonSchema":{"properties":{"file_path":{"type":"string"}},"type":"object"}}]}]},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
    ];

    #[test]
    fn the_body_on_the_wire_is_the_one_sent_before_the_rules_moved_to_the_provider() {
        for (model, effort, tools, wanted) in WIRE {
            let expected = json::parse(wanted).unwrap_or(Value::Null);
            assert_eq!(
                canon(&sent_at_most(model, effort, tools, 64_000)),
                canon(&expected),
                "{model} {effort}"
            );
        }
    }

    #[test]
    fn a_small_output_grows_past_the_thinking_budget() {
        let claude = sent_at_most("claude-opus-5-5-high", "low", false, 8192);
        assert_eq!(
            canon(claude.at("request").at("generationConfig")).to_json(),
            r#"{"maxOutputTokens":40960,"thinkingConfig":{"include_thoughts":true,"thinking_budget":32768}}"#
        );
        let gemini = sent_at_most("gemini-4-argon", "low", false, 8192);
        assert_eq!(
            canon(gemini.at("request").at("generationConfig")).to_json(),
            r#"{"maxOutputTokens":8192,"thinkingConfig":{"includeThoughts":true,"thinkingLevel":"low"}}"#
        );
    }

    #[test]
    fn a_turn_goes_to_the_daily_host_for_the_accounts_project() {
        let config = account_config();
        assert!(Antigravity.check(&config).is_ok());
        let request = encode(
            &Antigravity,
            &env(),
            &turn("gemini-3.8-flash-high", "high", false, 64_000),
            None,
            &config,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            request.url,
            "https://daily-cloudcode-pa.googleapis.com/v1internal:streamGenerateContent?alt=sse"
        );
        assert_eq!(header(&request.headers, "authorization"), Some("Bearer a"));
        assert!(header(&request.headers, "user-agent").is_some_and(|agent| {
            agent.starts_with("antigravity/hub/2.24.0 (aidev_client; os_type=linux; arch=amd64)")
        }));
        assert_eq!(request.body.text("model"), "gemini-3.8-flash-high");
        assert_eq!(request.body.text("project"), "account-1");
    }

    #[test]
    fn a_gemini_api_key_streams_from_the_models_own_path_with_the_bare_request() {
        let config = keyed("AIza-1");
        let request = encode(
            &Antigravity,
            &env(),
            &turn("model-1", "high", false, 64_000),
            None,
            &config,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            request.url,
            "https://generativelanguage.googleapis.com/v1beta/models/model-1:streamGenerateContent?alt=sse"
        );
        assert_eq!(header(&request.headers, "x-goog-api-key"), Some("AIza-1"));
        assert_eq!(header(&request.headers, "authorization"), None);
        for absent in [
            "project",
            "model",
            "request",
            "requestId",
            "userAgent",
            "requestType",
            "sessionId",
        ] {
            assert_eq!(request.body.at(absent), &Value::Null, "{absent}");
        }
        assert!(request.body.at("contents").as_array().is_some());
        assert!(request.body.at("generationConfig").is_object());
        assert_eq!(
            request.body.at("systemInstruction").list("parts")[0].text("text"),
            "Help the user."
        );
        assert!(Antigravity.check(&config).is_ok());
    }

    #[test]
    fn google_search_grounding_is_only_on_when_asked_for_with_a_key() {
        let search = sdk::ToolSpec {
            name: "WebSearch".to_string(),
            description: "Searches".to_string(),
            schema: Value::Object(Vec::new()),
        };
        let with_search = |setting: &str| {
            let mut env = Env::new(Antigravity.settings(), FakeHost::default());
            env.settings = std::mem::take(&mut env.settings).with("web_search", setting);
            let asked = Turn {
                tools: vec![search.clone(), read()],
                ..turn("gemini-3.8-flash", "high", true, 64_000)
            };
            encode(&Antigravity, &env, &asked, None, &keyed("AIza-1"))
                .map(|request| request.body)
                .unwrap_or_else(|e| panic!("{e}"))
        };
        let grounded = with_search("google");
        let tools = grounded.list("tools");
        assert_eq!(tools.len(), 2);
        assert!(tools[0].at("googleSearch").is_object());
        assert_eq!(
            tools[1].list("functionDeclarations")[0].text("name"),
            "Read"
        );
        assert_eq!(
            grounded
                .at("toolConfig")
                .at("includeServerSideToolInvocations"),
            &Value::Bool(true)
        );
        let plain = with_search("app");
        assert_eq!(plain.at("toolConfig"), &Value::Null);
        assert!(plain.list("tools")[0].at("googleSearch") == &Value::Null);
    }

    #[test]
    fn a_model_the_catalog_names_keeps_its_effort_free_of_the_provider() {
        let model = model_of(ID, "gemini-4-argon-high", sdk::Capabilities::default());
        let request = encode(
            &Antigravity,
            &env(),
            &turn("gemini-4-argon-high", "max", false, 64_000),
            Some(&model),
            &account_config(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let thinking = request
            .body
            .at("request")
            .at("generationConfig")
            .at("thinkingConfig");
        assert_eq!(thinking.to_json(), r#"{"includeThoughts":true}"#);
    }
}
