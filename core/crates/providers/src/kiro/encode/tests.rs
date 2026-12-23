use crate::jv::Jv;
use crate::kiro::Kiro;
use crate::kiro::testing::{ARN, env, signed_in};
use crate::support::host::{encode, header, turn_of};
use crate::wires::testing::{assistant, read_tool, text, user};
use sdk::{Cache, Intent, Provider, Turn};

const CHAT: &str = "AmazonCodeWhispererStreamingService.GenerateAssistantResponse";
const STREAMING: &str = "aws-sdk-rust/1.10.0 ua/2.1 api/codewhispererstreaming/0.1.19636 os/macos lang/rust/1.94.1 md/appVersion-3.6.0 app/AmazonQ-For-CLI";
const RUNTIME: &str = "aws-sdk-rust/1.10.0 ua/2.1 api/codewhispererruntime/0.1.19636 os/macos lang/rust/1.94.1 md/appVersion-3.6.0 app/AmazonQ-For-CLI";

#[test]
fn the_profile_arn_picks_the_region_of_both_services() {
    let env = env();
    assert_eq!(
        Kiro.base(&env.ctx(), &signed_in(ARN)),
        "https://runtime.eu-central-1.kiro.dev"
    );
    let call = Kiro
        .catalog(&env.ctx(), &signed_in(ARN), "")
        .unwrap()
        .unwrap_or_else(|| panic!("no call"));
    assert_eq!(call.url, "https://management.eu-central-1.kiro.dev/");
    assert_eq!(
        Kiro.base(&env.ctx(), &signed_in("")),
        "https://runtime.us-east-1.kiro.dev"
    );
    let evil = signed_in("arn:aws:codewhisperer:evil.host/x:1:p");
    assert_eq!(
        Kiro.base(&env.ctx(), &evil),
        "https://runtime.us-east-1.kiro.dev"
    );
}

#[test]
fn a_turn_names_the_bare_model_and_the_account() {
    let turn = Turn {
        messages: vec![
            user(vec![text("a")]),
            assistant(vec![text("b")]),
            user(vec![text("c")]),
        ],
        ..turn_of("kiro:claude-sonnet-4.5", "high")
    };
    let body = encode(&Kiro, &env(), &turn, None, &signed_in(ARN))
        .map(|request| request.body)
        .unwrap_or_else(|e| panic!("{e}"));
    let state = body.at("conversationState");
    let current = state.at("currentMessage").at("userInputMessage");
    assert_eq!(current.text("modelId"), "claude-sonnet-4.5");
    assert_eq!(current.text("origin"), "KIRO_CLI");
    let first = state.list("history")[0].at("userInputMessage");
    assert_eq!(first.text("modelId"), "claude-sonnet-4.5");
    assert_eq!(first.text("origin"), "KIRO_CLI");
    assert_eq!(body.text("profileArn"), ARN);
}

#[test]
fn a_turn_keeps_the_one_content_type_the_service_asks_for() {
    let turn = turn_of("kiro:claude-sonnet-4.5", "high");
    let request =
        encode(&Kiro, &env(), &turn, None, &signed_in(ARN)).unwrap_or_else(|e| panic!("{e}"));
    let declared: Vec<&str> = request
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        .map(|(_, value)| value.as_str())
        .collect();
    assert_eq!(declared, ["application/x-amz-json-1.0"]);
}

#[test]
fn it_is_served_from_the_profiles_region_with_its_token() {
    let env = env();
    let config = signed_in(ARN);
    assert!(Kiro.check(&config).is_ok());
    assert!(Kiro.check(&signed_in("")).is_err());
    let headers = Kiro.headers(&env.ctx(), &config);
    assert_eq!(header(&headers, "authorization"), Some("Bearer a"));
    assert_eq!(header(&headers, "x-amz-target"), Some(CHAT));
    assert_eq!(header(&headers, "user-agent"), Some(STREAMING));
    assert_eq!(header(&headers, "x-amz-user-agent"), Some(STREAMING));
    let catalog = Kiro
        .catalog(&env.ctx(), &config, "")
        .unwrap()
        .unwrap_or_else(|| panic!("no call"));
    assert_eq!(header(&catalog.headers, "user-agent"), Some(RUNTIME));
    assert_eq!(
        header(&catalog.headers, "x-amz-target"),
        Some("KiroControlPlaneBearerService.ListAvailableModels")
    );
}

fn marked(cache: Cache, kind: &str) -> json::Value {
    let mut env = env();
    env.settings = env.settings.with("cache_point", kind);
    let turn = Turn {
        messages: vec![
            user(vec![text("a")]),
            assistant(vec![text("b")]),
            user(vec![text("c")]),
        ],
        tools: vec![read_tool()],
        intent: Some(Intent {
            cache: Some(cache),
            key: None,
        }),
        ..turn_of("kiro:claude-sonnet-4.5", "high")
    };
    encode(&Kiro, &env, &turn, None, &signed_in(ARN))
        .map(|request| request.body)
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_cached_turn_marks_the_end_of_the_tools_and_the_current_message_and_nothing_else() {
    let body = marked(Cache::Long, "default");
    let state = body.at("conversationState");
    let current = state.at("currentMessage").at("userInputMessage");
    assert_eq!(current.at("cachePoint").to_json(), r#"{"type":"default"}"#);
    let tools = current.at("userInputMessageContext").list("tools");
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[1].to_json(), r#"{"cachePoint":{"type":"default"}}"#);
    assert!(
        !state
            .to_json()
            .replace(&current.to_json(), "")
            .contains("cachePoint")
    );
}

#[test]
fn a_one_off_call_or_an_empty_setting_marks_nothing() {
    for body in [marked(Cache::None, "default"), marked(Cache::Long, "")] {
        assert!(!body.to_json().contains("cachePoint"), "{}", body.to_json());
    }
}
