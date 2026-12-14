use crate::antigravity::testing::{env, signed_in};
use crate::antigravity::{Antigravity, ID};
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::host::{
    Env, FakeHost, encode, header, keyed, model_of, turn_of,
};
use json::Value;
use sdk::{Config, Provider, Turn};

fn read() -> sdk::ToolSpec {
    sdk::ToolSpec {
        name: "Read".to_string(),
        description: "Reads".to_string(),
        schema: json::parse(r#"{"type":"object","properties":{"file_path":{"type":"string"}}}"#)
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
