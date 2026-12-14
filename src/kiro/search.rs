use super::Kiro;
use super::encode::{runtime, signed};
use builtin::ai_providers::jv::{Jv, parse};
use builtin::obj;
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
mod tests;
