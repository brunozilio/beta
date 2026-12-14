use crate::kiro::Kiro;
use crate::kiro::testing::{ARN, env, json_of};
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::host::header;
use json::Value;
use sdk::{Config, Tokens, WebSearch};

fn searched(found: &str) -> Value {
    let text = Value::String(found.to_string()).to_json();
    json_of(&format!(
        r#"{{"jsonrpc":"2.0","id":"1","result":{{"content":[{{"type":"text","text":{text}}}],"isError":false}}}}"#
    ))
}

#[test]
fn a_web_search_is_an_mcp_tool_call_on_the_runtime_and_its_hits_are_read() {
    let found = r#"{"results":[{"title":"Rust 1.90","url":"https://blog.rust-lang.org/1.90","snippet":"Released today.","domain":"rust-lang.org"},{"url":""}],"totalResults":1,"query":"rust 1.90","error":null}"#;
    let hits = Kiro.hits(&searched(found)).unwrap_or_default();
    assert_eq!(hits.len(), 1);
    assert_eq!(
        (
            hits[0].title.as_str(),
            hits[0].url.as_str(),
            hits[0].snippet.as_str()
        ),
        (
            "Rust 1.90",
            "https://blog.rust-lang.org/1.90",
            "Released today."
        )
    );
    let config = Config {
        auth: Some(Tokens {
            access_token: "tok-1".to_string(),
            account_id: ARN.to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    };
    let call = Kiro
        .search(&env().ctx(), &config, "rust 1.90")
        .unwrap_or_else(|| panic!("no call"));
    assert_eq!(call.url, "https://runtime.eu-central-1.kiro.dev/");
    assert_eq!(
        header(&call.headers, "x-amz-target"),
        Some("AmazonCodeWhispererStreamingService.InvokeMCP")
    );
    assert_eq!(header(&call.headers, "authorization"), Some("Bearer tok-1"));
    let body = json_of(call.body.as_deref().unwrap_or("{}"));
    assert_eq!(
        (body.text("jsonrpc"), body.text("method")),
        ("2.0", "tools/call")
    );
    assert_eq!(
        body.at("params").to_json(),
        r#"{"name":"web_search","arguments":{"query":"rust 1.90"}}"#
    );
}

#[test]
fn a_search_the_service_refuses_is_an_error_with_its_reason() {
    let refused = json_of(
        r#"{"jsonrpc":"2.0","id":"1","error":{"code":-32602,"message":"Invalid tool parameters provided"}}"#,
    );
    assert!(
        Kiro.hits(&refused)
            .is_err_and(|e| e.contains("Invalid tool parameters"))
    );
    let failed = json_of(r#"{"result":{"content":[{"text":"boom"}],"isError":true}}"#);
    assert!(Kiro.hits(&failed).is_err_and(|e| e.contains("boom")));
    assert!(Kiro.hits(&searched("not json")).is_err());
    assert!(
        Kiro.hits(&searched(r#"{"error":"quota"}"#))
            .is_err_and(|e| e.contains("quota"))
    );
}
