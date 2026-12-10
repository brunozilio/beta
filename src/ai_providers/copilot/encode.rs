use super::Copilot;
use crate::ai_providers::jv::{Jv, Jx};
use crate::ai_providers::support::{EFFORTS, bearer, effort_index, nearest, pair};
use crate::ai_providers::wires::messages::cache_marks;
use crate::ai_providers::wires::responses::cache_key;
use crate::ai_providers::wires::{Hooks, Wire};
use crate::obj;
use json::Value;
use sdk::{Capabilities, Config, Ctx, Model, Provider, Turn};

const BUDGET_FLOOR: u64 = 1024;
fn wire_of(model: Option<&Model>) -> Wire {
    let endpoints = model
        .and_then(|found| found.capabilities.as_ref())
        .map(|caps| caps.endpoints.as_slice())
        .unwrap_or_default();
    if endpoints.iter().any(|each| each == "/v1/messages") {
        Wire::Messages
    } else if endpoints.iter().any(|each| each == "/responses") {
        Wire::Responses
    } else {
        Wire::Chat
    }
}

fn level(levels: &[String], effort: &str) -> String {
    if levels.is_empty() {
        return EFFORTS[effort_index(effort).unwrap_or(1).min(2)].to_string();
    }
    nearest(levels, effort)
}

fn budget(effort: &str) -> u64 {
    match effort {
        "low" => BUDGET_FLOOR,
        "medium" => BUDGET_FLOOR * 2,
        "xhigh" | "max" => 32_000,
        _ => BUDGET_FLOOR * 4,
    }
}

fn limit(caps: &Capabilities, asked: Option<f64>, fallback: u64) -> u64 {
    let most = caps.max_output_tokens.unwrap_or(fallback);
    asked.map_or(most, |asked| (asked.max(0.0) as u64).min(most))
}

fn messages_shape(body: &mut Value, caps: &Capabilities, effort: &str) {
    let max = limit(caps, body.number("max_tokens"), 8192);
    body.set("max_tokens", max.jx());
    body.remove("output_config");
    body.remove("thinking");
    let levels = &caps.reasoning_levels;
    if caps.adaptive_thinking || !levels.is_empty() {
        body.set(
            "thinking",
            obj! { "type" => "adaptive", "display" => "summarized" },
        );
        let chosen = if levels.is_empty() {
            effort.to_string()
        } else {
            level(levels, effort)
        };
        body.set("output_config", obj! { "effort" => chosen });
    } else if caps.reasoning {
        let most = max.max(BUDGET_FLOOR + 1);
        body.set("max_tokens", most.jx());
        let tokens = budget(effort).max(BUDGET_FLOOR).min(most - 1);
        body.set(
            "thinking",
            obj! { "type" => "enabled", "budget_tokens" => tokens },
        );
    }
}

fn responses_shape(body: &mut Value, caps: &Capabilities, effort: &str, turn: &Turn) {
    cache_key(
        body,
        turn.intent
            .as_ref()
            .and_then(|intent| intent.key.as_deref()),
    );
    if caps.reasoning || !caps.reasoning_levels.is_empty() {
        let chosen = level(&caps.reasoning_levels, effort);
        body.set(
            "reasoning",
            obj! { "effort" => chosen, "summary" => "auto" },
        );
    } else {
        body.remove("reasoning");
        body.remove("include");
    }
}

fn started_by_user(body: &Value) -> bool {
    let list = match body.at("messages").as_array() {
        Some(messages) => messages,
        None => body.list("input"),
    };
    let mut user = false;
    for item in list.iter().rev() {
        let (role, kind) = (item.text("role"), item.text("type"));
        if role == "assistant" || kind == "function_call" || kind == "reasoning" {
            break;
        }
        let answered = item
            .list("content")
            .iter()
            .any(|block| block.text("type") == "tool_result");
        if role == "tool" || kind == "function_call_output" || answered {
            return false;
        }
        user |= role == "user";
    }
    user
}

fn has_image(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(has_image),
        Value::Object(fields) => {
            ["image", "image_url", "input_image"].contains(&value.text("type"))
                || fields.iter().any(|(_, each)| has_image(each))
        }
        _ => false,
    }
}

pub struct CopilotHooks<'a, 'b> {
    pub ctx: &'a Ctx<'b>,
}

impl Hooks for CopilotHooks<'_, '_> {
    fn wire(&self, model: Option<&Model>) -> Wire {
        wire_of(model)
    }

    fn path(&self, _config: &Config, model: Option<&Model>, _body: &Value) -> String {
        match wire_of(model) {
            Wire::Messages => "/v1/messages",
            Wire::Responses => "/responses",
            _ => "/chat/completions",
        }
        .to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Copilot.headers(self.ctx, config)
    }

    fn shape(
        &self,
        model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        turn: &Turn,
    ) -> Result<(), String> {
        let caps = model
            .and_then(|found| found.capabilities.clone())
            .unwrap_or_default();
        match wire_of(model) {
            Wire::Chat => body.set(
                "max_tokens",
                limit(&caps, body.number("max_tokens"), 16_384).jx(),
            ),
            Wire::Responses => responses_shape(body, &caps, effort, turn),
            _ => {
                messages_shape(body, &caps, effort);
                let mark =
                    (turn.cache() != sdk::Cache::None).then(|| obj! { "type" => "ephemeral" });
                cache_marks(body, mark.as_ref());
            }
        }
        Ok(())
    }

    fn turn_headers(&self, model: Option<&Model>, body: &Value) -> Vec<(String, String)> {
        let by_user = started_by_user(body);
        let mut sent = vec![
            pair("x-initiator", if by_user { "user" } else { "agent" }),
            pair(
                "x-interaction-type",
                if by_user {
                    "conversation-user"
                } else {
                    "conversation-agent"
                },
            ),
        ];
        if has_image(body) {
            sent.push(pair("copilot-vision-request", "true"));
        }
        if wire_of(model) == Wire::Messages {
            sent.push(pair("anthropic-version", "2023-06-01"));
        }
        sent
    }
}

pub fn user_agent(ctx: &Ctx) -> String {
    format!(
        "copilot/{} ({}) term/unknown",
        ctx.settings.get("version"),
        ctx.platform.os
    )
}

pub fn headers(ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
    let mut sent = vec![pair("accept", "text/event-stream")];
    if config.auth.is_some() {
        let settings = ctx.settings;
        sent.extend([
            bearer(config.access_token()),
            pair("copilot-integration-id", settings.get("integration")),
            pair(
                "editor-version",
                &format!("copilot/{}", settings.get("version")),
            ),
            pair("user-agent", &user_agent(ctx)),
            pair("openai-intent", "conversation-agent"),
            pair("x-github-api-version", settings.get("api_version")),
        ]);
    }
    sent
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::copilot::testing::{levels, signed_config};
    use crate::ai_providers::copilot::{Copilot, ID};
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::support::host::{
        Env, FakeHost, encode, header, model_of as modeled, turn_of,
    };
    use crate::ai_providers::wires::testing::{assistant, call, result, text, user};
    use json::Value;
    use sdk::{Cache, Capabilities, Config, Intent, Model, Provider, Turn};

    fn served(endpoints: &[&str], caps: Capabilities) -> Model {
        let endpoints = endpoints.iter().map(|each| (*each).to_string()).collect();
        modeled(ID, "m", Capabilities { endpoints, ..caps })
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
        let body = sent(Some(&served(&["/v1/messages"], caps)), &turn).body;
        let kept = ["max_tokens", "thinking", "output_config"]
            .into_iter()
            .filter_map(|key| body.get(key).map(|v| (key.to_string(), v.clone())));
        Value::Object(kept.collect())
    }

    #[test]
    fn claude_through_copilot_marks_the_system_the_tools_and_the_conversation_unless_asked_not_to()
    {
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
        let body = sent(
            Some(&served(&["/v1/messages"], Capabilities::default())),
            &turn,
        )
        .body;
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
            &["/responses"],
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
            Some(&served(&["/responses"], Capabilities::default())),
            &turn_of("m", "high"),
        )
        .body;
        assert!(plain.get("reasoning").is_none() && plain.get("include").is_none());
        let chat = served(
            &[],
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
    fn each_model_is_served_on_the_best_api_it_offers() {
        let all = ["/chat/completions", "/responses", "/v1/messages"];
        let url = |model: Option<&Model>| sent(model, &turn_of("m", "high")).url;
        assert_eq!(
            url(Some(&served(&all, Capabilities::default()))),
            "https://api.githubcopilot.com/v1/messages"
        );
        assert_eq!(
            url(Some(&served(&all[..2], Capabilities::default()))),
            "https://api.githubcopilot.com/responses"
        );
        assert_eq!(
            url(Some(&served(&all[..1], Capabilities::default()))),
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
        let messages = served(&["/v1/messages"], Capabilities::default());
        let responses = served(&["/responses"], Capabilities::default());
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
        let responses = served(&["/responses"], Capabilities::default());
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
        let call = Copilot
            .catalog(&env.ctx(), &config, "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://api.business.githubcopilot.com/models");
    }
}
