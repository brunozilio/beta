use super::IDENTITY;
use crate::claude::testing::env;
use crate::claude::{Claude, ID};
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::host::{
    encode, header, keyed, model_of, subscription, turn_of,
};
use builtin::ai_providers::wires::testing::read_tool;
use json::Value;
use sdk::{Cache, Capabilities, Config, Intent, Turn};

fn turn(model: &str, cache: Cache, tools: bool) -> Turn {
    let intent = Some(Intent {
        cache: Some(cache),
        key: Some("k".to_string()),
    });
    Turn {
        intent,
        tools: if tools { vec![read_tool()] } else { Vec::new() },
        ..turn_of(model, "high")
    }
}

fn sent(
    config: &Config,
    turn: &Turn,
    model: Option<&sdk::Model>,
) -> Result<sdk::Request, sdk::Refusal> {
    encode(&Claude, &env(), turn, model, config)
}

fn body(config: &Config, cache: Cache) -> Value {
    sent(config, &turn("model-1", cache, true), None)
        .map(|request| request.body)
        .unwrap_or(Value::Null)
}

#[test]
fn a_turn_goes_to_the_messages_api_signed_in() {
    let request = sent(&subscription(), &turn("model-1", Cache::Short, false), None)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(request.url, "https://api.anthropic.com/v1/messages");
    let headers = &request.headers;
    assert_eq!(header(headers, "x-api-key"), None);
    assert_eq!(
        header(headers, "anthropic-beta"),
        Some("claude-code-20250219,oauth-2025-04-20")
    );
    assert_eq!(
        header(headers, "anthropic-client-platform"),
        Some("claude_code_cli")
    );
    assert_eq!(header(headers, "anthropic-client-version"), Some("2.1.330"));
    assert_eq!(
        header(headers, "user-agent"),
        Some("claude-cli/2.1.330 (external, cli)")
    );
    assert_eq!(header(headers, "anthropic-version"), Some("2023-06-01"));
    assert_eq!(header(headers, "authorization"), Some("Bearer access-1"));
    assert_eq!(
        request.body.at("system").as_list()[0].text("text"),
        IDENTITY
    );
    assert_eq!(
        request.body.at("system").as_list()[1].text("text"),
        "Help the user."
    );
}

#[test]
fn the_system_prompt_the_tools_and_the_conversation_are_cached_for_the_short_lifetime() {
    let sent = body(&subscription(), Cache::Short);
    let short = r#"{"type":"ephemeral","ttl":"5m"}"#;
    assert_eq!(sent.at("cache_control").to_json(), short);
    assert!(
        sent.at("system").as_list()[0]
            .get("cache_control")
            .is_none()
    );
    assert_eq!(
        sent.at("system").as_list()[1].at("cache_control").to_json(),
        short
    );
    assert_eq!(
        sent.at("tools").as_list()[0].at("cache_control").to_json(),
        short
    );
}

#[test]
fn a_session_turn_keeps_its_cache_for_the_configured_long_lifetime() {
    let sent = body(&subscription(), Cache::Long);
    let long = r#"{"type":"ephemeral","ttl":"1h"}"#;
    assert_eq!(sent.at("cache_control").to_json(), long);
    assert_eq!(
        sent.at("tools").as_list()[0].at("cache_control").to_json(),
        long
    );
}

#[test]
fn a_one_off_call_marks_nothing_to_cache() {
    let sent = body(&subscription(), Cache::None);
    assert!(sent.get("cache_control").is_none());
    assert!(
        sent.at("system").as_list()[1]
            .get("cache_control")
            .is_none()
    );
    assert!(sent.at("tools").as_list()[0].get("cache_control").is_none());
}

fn thought(model: &str, effort: &str, chosen: Option<&sdk::Model>) -> Result<Value, sdk::Refusal> {
    let turn = Turn {
        max_tokens: 4096,
        ..turn_of(model, effort)
    };
    sent(&subscription(), &turn, chosen).map(|request| request.body)
}

#[test]
fn the_chosen_effort_reaches_an_adaptive_model() {
    let model = model_of(ID, "claude-opus-5-5", Capabilities::default());
    let body = thought("claude-opus-5-5", "high", Some(&model)).unwrap_or(Value::Null);
    assert_eq!(body.at("output_config").text("effort"), "high");
    assert_eq!(body.at("thinking").text("type"), "adaptive");
}

#[test]
fn modern_claude_models_think_adaptively_with_the_effort() {
    for name in [
        "claude-opus-5",
        "claude-sonnet-5-5",
        "claude-opus-4-6",
        "claude-haiku-5-5",
    ] {
        let body = thought(name, "low", None).unwrap_or(Value::Null);
        assert_eq!(
            body.at("thinking").to_json(),
            r#"{"type":"adaptive","display":"summarized"}"#,
            "{name}"
        );
        assert_eq!(
            body.at("output_config").to_json(),
            r#"{"effort":"low"}"#,
            "{name}"
        );
    }
    let dialed = thought("claude-opus-4-5", "high", None).unwrap_or(Value::Null);
    assert_eq!(dialed.at("output_config").to_json(), r#"{"effort":"high"}"#);
    assert!(dialed.get("thinking").is_none());
    for name in ["claude-opus-50", "claude-sonnet-4-5", "claude-fable-5-1"] {
        let plain = thought(name, "high", None).unwrap_or(Value::Null);
        assert!(
            plain.get("thinking").is_none() && plain.get("output_config").is_none(),
            "{name}"
        );
    }
}

#[test]
fn an_effort_the_catalog_does_not_list_is_refused_and_adaptive_follows_the_catalog() {
    let caps = Capabilities {
        adaptive_thinking: true,
        reasoning_levels: vec!["low".to_string()],
        ..Capabilities::default()
    };
    let model = model_of(ID, "claude-next", caps);
    let refused = thought("claude-next", "high", Some(&model));
    assert!(refused.is_err_and(|refusal| refusal.message.contains("does not support")));
    let low = thought("claude-next", "low", Some(&model)).unwrap_or(Value::Null);
    assert_eq!(
        low.at("thinking").to_json(),
        r#"{"type":"adaptive","display":"summarized"}"#
    );
}

#[test]
fn it_speaks_as_claude_code_and_limits_the_output_to_what_the_model_declares() {
    let body = thought("claude-sonnet-4-5", "high", None).unwrap_or(Value::Null);
    assert_eq!(body.at("system").as_list()[0].text("text"), IDENTITY);
    assert_eq!(body.number("max_tokens"), Some(8192.0));
    let shaped = |declared: Option<u64>, asked: u64| {
        let caps = Capabilities {
            max_output_tokens: declared,
            ..Capabilities::default()
        };
        let model = model_of(ID, "claude-sonnet-4-5", caps);
        let turn = Turn {
            max_tokens: asked,
            ..turn_of("claude-sonnet-4-5", "high")
        };
        sent(&subscription(), &turn, Some(&model))
            .map(|r| r.body.number("max_tokens"))
            .unwrap_or(None)
    };
    assert_eq!(shaped(Some(32_000), 64_000), Some(32_000.0));
    assert_eq!(shaped(Some(128_000), 64_000), Some(64_000.0));
    assert_eq!(shaped(None, 64_000), Some(8192.0));
}

#[test]
fn an_api_key_speaks_the_messages_api_without_the_subscription_headers() {
    let request = sent(&keyed("sk-ant-api03-1"), &turn_of("model-1", "high"), None)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(request.url, "https://api.anthropic.com/v1/messages");
    assert_eq!(
        header(&request.headers, "authorization"),
        Some("Bearer sk-ant-api03-1")
    );
    assert_eq!(
        header(&request.headers, "anthropic-version"),
        Some("2026-10-21")
    );
    for absent in [
        "x-api-key",
        "anthropic-beta",
        "x-app",
        "anthropic-workspace-id",
    ] {
        assert_eq!(header(&request.headers, absent), None, "{absent}");
    }
    let system = request.body.at("system").to_json();
    assert!(!system.contains("Claude Code") && system.contains("Help the user."));
}
