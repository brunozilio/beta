use crate::chatgpt::testing::env;
use crate::chatgpt::{Chatgpt, ID};
use crate::jv::Jv;
use crate::support::host::{encode, header, keyed, model_of, subscription, turn_of};
use crate::wires::testing::{assistant, call, result, text, user};
use json::Value;
use sdk::{Cache, Capabilities, Config, Intent, Provider, Turn};

const CODEX: &str = "You are Codex, based on GPT-5. You are running as a coding agent in the Codex CLI on a user's computer.";

fn sent(turn: &Turn, config: &Config) -> sdk::Request {
    encode(&Chatgpt, &env(), turn, None, config).unwrap_or_else(|e| panic!("{e}"))
}

fn no_key(turn: Turn) -> Turn {
    Turn {
        intent: Some(Intent {
            cache: Some(Cache::Short),
            key: None,
        }),
        ..turn
    }
}

#[test]
fn a_conversations_cache_key_also_names_its_session() {
    let config = subscription();
    let keyed_turn = Turn {
        intent: Some(Intent {
            cache: Some(Cache::Short),
            key: Some("c-1".to_string()),
        }),
        ..turn_of("gpt-5", "high")
    };
    let request = sent(&keyed_turn, &config);
    assert_eq!(header(&request.headers, "session_id"), Some("c-1"));
    let open = sent(&no_key(turn_of("gpt-5", "high")), &config);
    assert_eq!(header(&open.headers, "session_id"), None);
}

#[test]
fn codex_gets_its_instructions_effort_and_no_strict_tools() {
    let tool = sdk::ToolSpec {
        name: "t".to_string(),
        description: String::new(),
        schema: Value::Object(Vec::new()),
    };
    let turn = Turn {
        system: "be brief".to_string(),
        tools: vec![tool],
        ..turn_of("gpt-5", "max")
    };
    let body = sent(&turn, &subscription()).body;
    assert!(body.text("instructions").starts_with(CODEX));
    assert!(body.text("instructions").ends_with("be brief"));
    assert_eq!(
        body.at("reasoning").to_json(),
        r#"{"effort":"xhigh","summary":"auto"}"#
    );
    assert_eq!(body.at("tool_choice"), &Value::Null);
    assert_eq!(body.list("tools")[0].at("strict"), &Value::Null);
}

#[test]
fn a_turn_goes_to_the_codex_backend_for_the_account() {
    let request = sent(&turn_of("model-1", "high"), &subscription());
    let headers = &request.headers;
    let body = &request.body;
    assert_eq!(
        request.url,
        "https://chatgpt.com/backend-api/codex/responses"
    );
    assert_eq!(header(headers, "chatgpt-account-id"), Some("account-1"));
    assert_eq!(header(headers, "originator"), Some("codex_cli_rs"));
    assert_eq!(
        header(headers, "user-agent"),
        Some("codex_cli_rs/0.172.0 (Mac OS 26.2.0; arm64) Apple_Terminal/464")
    );
    assert_eq!(header(headers, "version"), Some("0.172.0"));
    assert_eq!(header(headers, "session_id"), Some("conversation-1"));
    assert_eq!(body.at("reasoning").text("effort"), "high");
    assert_eq!(body.at("text").text("verbosity"), "medium");
    assert_eq!(body.at("store"), &Value::Bool(false));
    assert_eq!(body.at("max_output_tokens"), &Value::Null);
    assert_eq!(body.text("prompt_cache_key"), "conversation-1");
    assert_eq!(body.at("intent"), &Value::Null);
}

#[test]
fn the_body_is_declared_as_json_with_a_subscription_or_a_key() {
    for config in [subscription(), keyed("sk-proj-1")] {
        let request = sent(&turn_of("model-1", "high"), &config);
        assert_eq!(
            header(&request.headers, "content-type"),
            Some("application/json")
        );
    }
}

#[test]
fn an_effort_outside_the_catalog_fails_before_sending() {
    let caps = Capabilities {
        reasoning: true,
        reasoning_levels: vec!["low".to_string()],
        ..Capabilities::default()
    };
    let model = model_of(ID, "gpt-test", caps);
    let refused = encode(
        &Chatgpt,
        &env(),
        &turn_of("gpt-test", "high"),
        Some(&model),
        &subscription(),
    );
    assert!(refused.is_err_and(|error| error.message.contains("does not support")));
    let low = encode(
        &Chatgpt,
        &env(),
        &turn_of("gpt-test", "low"),
        Some(&model),
        &subscription(),
    );
    assert!(low.is_ok());
}

#[test]
fn tools_a_search_loaded_stay_in_the_conversation_for_openais_newer_models() {
    let loaded = "Loaded; call them from now on:\n[{\"name\":\"a\"}]";
    let tools = ["ToolSearch", "a"]
        .iter()
        .map(|name| sdk::ToolSpec {
            name: (*name).to_string(),
            description: String::new(),
            schema: Value::Object(Vec::new()),
        })
        .collect::<Vec<_>>();
    let body = |model: &str| {
        let turn = Turn {
            messages: vec![
                user(vec![text("go")]),
                assistant(vec![call("s1", "ToolSearch", "{}")]),
                user(vec![result("s1", loaded, false)]),
            ],
            tools: tools.clone(),
            ..turn_of(model, "high")
        };
        sent(&turn, &subscription()).body
    };
    let kinds = |body: &Value| -> Vec<String> {
        body.list("input")
            .iter()
            .map(|item| item.text("type").to_string())
            .collect()
    };
    let names = |body: &Value| -> Vec<String> {
        body.list("tools")
            .iter()
            .map(|tool| tool.text("name").to_string())
            .collect()
    };
    let sol = body("gpt-5.6-sol");
    assert!(kinds(&sol).contains(&"additional_tools".to_string()));
    assert_eq!(names(&sol), vec!["ToolSearch"]);
    let old = body("gpt-5");
    assert!(!kinds(&old).contains(&"additional_tools".to_string()));
    assert_eq!(names(&old), vec!["ToolSearch", "a"]);
}

#[test]
fn the_tokens_and_the_account_go_in_the_headers() {
    let env = env();
    let config = subscription();
    let sent = Chatgpt.headers(&env.ctx(), &config);
    assert_eq!(header(&sent, "chatgpt-account-id"), Some("account-1"));
    assert_eq!(header(&sent, "authorization"), Some("Bearer access-1"));
    assert_eq!(header(&sent, "openai-beta"), Some("responses=experimental"));
    assert_eq!(
        Chatgpt.base(&env.ctx(), &config),
        "https://chatgpt.com/backend-api/codex"
    );
}

#[test]
fn an_api_key_speaks_the_public_responses_api_without_the_codex_headers() {
    let config = keyed("sk-proj-1");
    let request = sent(&turn_of("model-1", "high"), &config);
    assert_eq!(request.url, "https://api.openai.com/v1/responses");
    assert_eq!(
        header(&request.headers, "authorization"),
        Some("Bearer sk-proj-1")
    );
    for absent in ["chatgpt-account-id", "originator", "openai-beta"] {
        assert_eq!(header(&request.headers, absent), None, "{absent}");
    }
    let instructions = request.body.text("instructions");
    assert!(!instructions.contains("Codex"));
    assert!(instructions.contains("Help the user."));
    assert_eq!(request.body.text("model"), "model-1");
}
