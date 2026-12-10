use super::Kiro;
use super::encode::{runtime, signed};
use crate::ai_providers::jv::{Jv, parse};
use crate::obj;
use json::Value;
use sdk::{Call, Config, Ctx, Hit, WebSearch};

const SEARCH: &str = "AmazonCodeWhispererStreamingService.InvokeMCP";

impl WebSearch for Kiro {
    fn search(&self, ctx: &Ctx, config: &Config, query: &str) -> Option<Call> {
        let body = obj! {
            "jsonrpc" => "2.0",
            "id" => "1",
            "method" => "tools/call",
            "params" => obj! {
                "name" => "web_search",
                "arguments" => obj! { "query" => query },
            },
        };
        Some(Call {
            url: format!("{}/", runtime(ctx, config.account())),
            headers: signed(ctx, config.access_token(), SEARCH),
            body: Some(body.to_json()),
        })
    }

    fn hits(&self, value: &Value) -> Result<Vec<Hit>, String> {
        let error = value.at("error");
        if !matches!(error, Value::Null) {
            let shown = error
                .at("message")
                .as_str()
                .map_or_else(|| error.to_json(), str::to_string);
            return Err(format!("Kiro's web search refused: {shown}"));
        }
        let result = value.at("result");
        let text: String = result
            .list("content")
            .iter()
            .map(|part| part.text("text"))
            .collect();
        if result.at("isError") == &Value::Bool(true) {
            return Err(format!("Kiro's web search failed: {text}"));
        }
        let found = parse(&text).ok_or("Kiro's web search answered without results")?;
        if let Some(failed) = found.at("error").as_str() {
            return Err(format!("Kiro's web search failed: {failed}"));
        }
        Ok(found
            .list("results")
            .iter()
            .filter_map(|item| {
                let url = item.at("url").as_str().filter(|url| !url.is_empty())?;
                Some(Hit {
                    title: item.at("title").as_str().unwrap_or(url).to_string(),
                    url: url.to_string(),
                    snippet: item.text("snippet").to_string(),
                })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::kiro::Kiro;
    use crate::ai_providers::kiro::testing::{ARN, env, json_of};
    use crate::ai_providers::support::host::header;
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
}
