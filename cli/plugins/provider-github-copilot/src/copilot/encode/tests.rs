use crate::copilot::testing::{levels, signed_config};
use crate::copilot::{Copilot, ID};
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::host::{
    Env, FakeHost, encode, header, model_of as modeled, turn_of,
};
use builtin::ai_providers::wires::testing::{assistant, call, result, text, user};
use json::Value;
use sdk::{Cache, Capabilities, Config, Intent, Model, Provider, Turn};

const MESSAGES: &str = "claude-sonnet-5.5";
const RESPONSES: &str = "gpt-5.6-sol";
const CHAT: &str = "gemini-4-argon";

fn served(id: &str, caps: Capabilities) -> Model {
    modeled(ID, id, caps)
}

fn sent(model: Option<&Model>, turn: &Turn) -> sdk::Request {
    encode(
        &Copilot,
        &Env::new(Copilot.settings(), FakeHost::default()),
        turn,
        model,
        &signed_config(),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

fn none() -> Option<Intent> {
    Some(Intent {
        cache: Some(Cache::None),
        key: None,
    })
}

fn shaped_messages(caps: Capabilities, effort: &str) -> Value {
    let turn = Turn {
        max_tokens: 64_000,
        intent: none(),
        ..turn_of("m", effort)
    };
    let body = sent(Some(&served(MESSAGES, caps)), &turn).body;
    let kept = ["max_tokens", "thinking", "output_config"]
        .into_iter()
        .filter_map(|key| body.get(key).map(|v| (key.to_string(), v.clone())));
    Value::Object(kept.collect())
}

#[test]
fn claude_through_copilot_marks_the_system_the_tools_and_the_conversation_unless_asked_not_to() {
    let tool = sdk::ToolSpec {
        name: "a".to_string(),
        description: String::new(),
        schema: Value::Object(Vec::new()),
    };
    let turn = Turn {
        tools: vec![tool],
        intent: Some(Intent {
            cache: Some(Cache::Long),
            key: None,
        }),
        ..turn_of("m", "high")
    };
    let body = sent(Some(&served(MESSAGES, Capabilities::default())), &turn).body;
    let mark = r#"{"type":"ephemeral"}"#;
    assert_eq!(body.at("cache_control").to_json(), mark);
    assert_eq!(
        body.at("system").as_list()[0].at("cache_control").to_json(),
        mark
    );
    assert_eq!(
        body.at("tools").as_list()[0].at("cache_control").to_json(),
        mark
    );
}

#[test]
fn claude_with_reasoning_effort_thinks_adaptively_at_an_offered_effort() {
    let caps = Capabilities {
        reasoning_levels: levels(&["low", "medium", "high"]),
        max_output_tokens: Some(32_000),
        ..Capabilities::default()
    };
    assert_eq!(
        shaped_messages(caps, "max").to_json(),
        r#"{"max_tokens":32000,"thinking":{"type":"adaptive","display":"summarized"},"output_config":{"effort":"high"}}"#
    );
    let adaptive = shaped_messages(
        Capabilities {
            adaptive_thinking: true,
            ..Capabilities::default()
        },
        "xhigh",
    );
    assert_eq!(
        adaptive.at("output_config").to_json(),
        r#"{"effort":"xhigh"}"#
    );
    assert_eq!(adaptive.number("max_tokens"), Some(8192.0));
}

#[test]
fn claude_with_thinking_only_gets_the_copilot_cli_budget() {
    let reasoning = || Capabilities {
        reasoning: true,
        ..Capabilities::default()
    };
    let medium = shaped_messages(reasoning(), "medium");
    assert_eq!(
        medium.at("thinking").to_json(),
        r#"{"type":"enabled","budget_tokens":2048}"#
    );
    assert!(medium.get("output_config").is_none());
    assert_eq!(
        shaped_messages(reasoning(), "low")
            .at("thinking")
            .number("budget_tokens"),
        Some(1024.0)
    );
    assert_eq!(
        shaped_messages(reasoning(), "max")
            .at("thinking")
            .number("budget_tokens"),
        Some(8191.0)
    );
    assert_eq!(
        shaped_messages(Capabilities::default(), "high").to_json(),
        r#"{"max_tokens":8192}"#
    );
}

#[test]
fn responses_reason_at_the_nearest_offered_level_and_chat_stays_within_the_output_limit() {
    let model = served(
        RESPONSES,
        Capabilities {
            reasoning_levels: levels(&["low", "medium", "high"]),
            ..Capabilities::default()
        },
    );
    let body = sent(Some(&model), &turn_of("m", "max")).body;
    assert_eq!(
        body.at("reasoning").to_json(),
        r#"{"effort":"high","summary":"auto"}"#
    );
    let plain = sent(
        Some(&served(RESPONSES, Capabilities::default())),
        &turn_of("m", "high"),
    )
    .body;
    assert!(plain.get("reasoning").is_none() && plain.get("include").is_none());
    let chat = served(
        CHAT,
        Capabilities {
            max_output_tokens: Some(4096),
            ..Capabilities::default()
        },
    );
    assert_eq!(
        sent(
            Some(&chat),
            &Turn {
                max_tokens: 64_000,
                ..turn_of("m", "high")
            }
        )
        .body
        .number("max_tokens"),
        Some(4096.0)
    );
}

#[test]
fn each_model_family_is_served_on_the_api_copilot_offers_it_on() {
    let url = |model: Option<&Model>| sent(model, &turn_of("m", "high")).url;
    assert_eq!(
        url(Some(&served(MESSAGES, Capabilities::default()))),
        "https://api.githubcopilot.com/v1/messages"
    );
    assert_eq!(
        url(Some(&served(RESPONSES, Capabilities::default()))),
        "https://api.githubcopilot.com/responses"
    );
    assert_eq!(
        url(Some(&served(CHAT, Capabilities::default()))),
        "https://api.githubcopilot.com/chat/completions"
    );
    assert_eq!(url(None), "https://api.githubcopilot.com/chat/completions");
}

#[test]
fn calls_carry_the_copilot_cli_identity() {
    let env = Env::new(Copilot.settings(), FakeHost::default());
    let headers = Copilot.headers(&env.ctx(), &signed_config());
    assert_eq!(header(&headers, "authorization"), Some("Bearer gho_x"));
    assert_eq!(
        header(&headers, "copilot-integration-id"),
        Some("copilot-developer-cli")
    );
    assert_eq!(
        header(&headers, "openai-intent"),
        Some("conversation-agent")
    );
    assert_eq!(header(&headers, "x-github-api-version"), Some("2026-06-01"));
    assert_eq!(header(&headers, "editor-version"), Some("copilot/1.0.62"));
}

#[test]
fn only_a_turn_the_user_started_is_billed_as_theirs() {
    let messages = served(MESSAGES, Capabilities::default());
    let responses = served(RESPONSES, Capabilities::default());
    let headers = |model: Option<&Model>, list: Vec<sdk::Message>| {
        sent(
            model,
            &Turn {
                messages: list,
                ..turn_of("m", "high")
            },
        )
        .headers
    };
    let used = || assistant(vec![call("t1", "Read", "{}")]);
    let asked = headers(
        None,
        vec![
            user(vec![text("x")]),
            assistant(vec![text("hi")]),
            user(vec![text("go")]),
        ],
    );
    assert_eq!(header(&asked, "x-initiator"), Some("user"));
    let agent = headers(
        None,
        vec![
            user(vec![text("x")]),
            used(),
            user(vec![result("t1", "ok", false), text("note")]),
        ],
    );
    assert_eq!(header(&agent, "x-initiator"), Some("agent"));
    let through = headers(
        Some(&messages),
        vec![
            user(vec![text("x")]),
            used(),
            user(vec![result("t1", "ok", false)]),
        ],
    );
    assert_eq!(
        header(&through, "x-interaction-type"),
        Some("conversation-agent")
    );
    assert_eq!(header(&through, "anthropic-version"), Some("2023-06-01"));
    let item = headers(
        Some(&responses),
        vec![
            user(vec![text("x")]),
            used(),
            user(vec![result("t1", "ok", false)]),
        ],
    );
    assert_eq!(header(&item, "x-initiator"), Some("agent"));
}

#[test]
fn a_fresh_image_turn_asks_for_vision() {
    let responses = served(RESPONSES, Capabilities::default());
    let image = sdk::Block::Image(sdk::Image {
        media_type: "image/png".to_string(),
        data: "aGk=".to_string(),
    });
    let fresh = sent(
        Some(&responses),
        &Turn {
            messages: vec![user(vec![image])],
            ..turn_of("m", "high")
        },
    )
    .headers;
    assert_eq!(
        (
            header(&fresh, "x-initiator"),
            header(&fresh, "copilot-vision-request")
        ),
        (Some("user"), Some("true"))
    );
}

#[test]
fn a_turn_without_known_endpoints_goes_to_chat_completions_on_the_account_api() {
    let config = Config {
        base_url: "https://api.business.githubcopilot.com".to_string(),
        ..signed_config()
    };
    let env = Env::new(Copilot.settings(), FakeHost::default());
    let request = encode(&Copilot, &env, &turn_of("model-1", "high"), None, &config)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        request.url,
        "https://api.business.githubcopilot.com/chat/completions"
    );
    assert_eq!(
        request.body.at("messages").as_list()[0].to_json(),
        r#"{"role":"system","content":"Help the user."}"#
    );
    assert_eq!(header(&request.headers, "x-initiator"), Some("user"));
    let call = Copilot.catalog(&env.ctx(), &config, "").unwrap().unwrap();
    assert_eq!(call.url, "https://api.business.githubcopilot.com/models");
}
