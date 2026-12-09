use crate::jv::{Jv, Jx, parse};
use crate::obj;
use crate::prices::anthropic::anthropic;
use crate::prices::openai::{openai, sol_promotion};
use crate::prices::vertex::vertex;
use crate::prices::{PRICE_DATE, always, dated, merge, short_writes};
use crate::support::limits::{instant, monthly, number, pick, titled, window};
use crate::support::oauth::form;
use crate::support::{bearer, get, items, pair};
use crate::wires::catalog::positive;
use crate::wires::messages::cache_marks;
use crate::wires::responses::cache_key;
use crate::wires::{Hooks, Wire, classify_with, encode_with, frame_with};
use crate::wires::{chat, responses};
use json::Value;
use sdk::{
    Access, Call, Capabilities, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Kind, Model,
    Page, Plan, Provider, Refusal, Refused, Request, Setting, State, Tokens, Turn,
};

pub const ID: &str = "copilot-subscription";
const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
const MAX_INTERVAL: u64 = 60;
const BUDGET_FLOOR: u64 = 1024;
const ORDER: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const QUOTAS: [(&str, [&str; 3]); 3] = [
    (
        "premium_interactions",
        [
            "Premium requests",
            "Solicitudes premium",
            "Requisições premium",
        ],
    ),
    ("chat", ["Chat", "Chat", "Chat"]),
    (
        "completions",
        ["Completions", "Autocompletado", "Autocompletar"],
    ),
];

const fn setting(key: &'static str, default: &'static str, description: &'static str) -> Setting {
    Setting {
        key,
        default,
        description,
    }
}

const SETTINGS: [Setting; 9] = [
    setting("client_id", "Ov23ctDVkRmgkPke0Mmm", "The OAuth client id"),
    setting(
        "device_code_url",
        "https://github.com/login/device/code",
        "Where the device sign-in starts",
    ),
    setting(
        "token_url",
        "https://github.com/login/oauth/access_token",
        "Where tokens are issued and renewed",
    ),
    setting(
        "user_url",
        "https://api.github.com/copilot_internal/user",
        "Where the signed-in user is read",
    ),
    setting("api", "https://api.githubcopilot.com", "The model API"),
    setting(
        "scopes",
        "read:user",
        "The OAuth scopes, separated by spaces",
    ),
    setting("version", "1.0.62", "The client version sent"),
    setting("api_version", "2026-06-01", "The API version sent"),
    setting(
        "integration",
        "copilot-developer-cli",
        "The integration id sent",
    ),
];

pub struct Copilot;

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
    let asked = ORDER.iter().position(|known| *known == effort).unwrap_or(1);
    if levels.is_empty() {
        return ORDER[asked.min(2)].to_string();
    }
    ORDER[..=asked]
        .iter()
        .rev()
        .find(|each| levels.iter().any(|known| known == *each))
        .map_or_else(|| levels[0].clone(), |each| (*each).to_string())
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

struct CopilotHooks<'a, 'b> {
    ctx: &'a Ctx<'b>,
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

fn refused(status: u16, text: &str) -> Refusal {
    let found = responses::classify(status, text);
    if found.kind != Kind::Provider {
        return found;
    }
    let other = chat::classify(status, text);
    if other.kind == Kind::TooLong {
        other
    } else {
        found
    }
}

fn user_agent(ctx: &Ctx) -> String {
    format!(
        "copilot/{} ({}) term/unknown",
        ctx.settings.get("version"),
        ctx.platform.os
    )
}

fn user_headers(ctx: &Ctx, token: &str) -> Vec<(String, String)> {
    vec![
        bearer(token),
        pair("accept", "application/vnd.github+json"),
        pair("x-github-api-version", "2022-11-28"),
        pair("user-agent", &user_agent(ctx)),
    ]
}

fn model_of(item: &Value) -> Option<Model> {
    let id = item.text("id").trim();
    let picked = item.at("model_picker_enabled") != &Value::Bool(false)
        || item.at("policy").text("state") == "enabled";
    let kind = item.at("capabilities").at("type");
    let chats = kind.as_str().is_none_or(|kind| kind == "chat");
    if id.is_empty() || item.at("custom_model") == &Value::Bool(true) || !picked || !chats {
        return None;
    }
    let limits = item.at("capabilities").at("limits");
    let supports = item.at("capabilities").at("supports");
    let label = item.text("name").trim();
    let mut found = Model::new(ID, id, if label.is_empty() { id } else { label });
    found.window = positive(limits.at("max_context_window_tokens"));
    let levels: Vec<String> = supports
        .list("reasoning_effort")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let flag = |key: &str| supports.at(key) == &Value::Bool(true);
    found.capabilities = Some(Capabilities {
        reasoning: !levels.is_empty()
            || flag("reasoning_effort")
            || flag("thinking")
            || flag("adaptive_thinking")
            || positive(supports.at("max_thinking_budget")).is_some(),
        adaptive_thinking: flag("adaptive_thinking"),
        max_output_tokens: positive(limits.at("max_output_tokens")),
        reasoning_levels: levels,
        endpoints: item
            .list("supported_endpoints")
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        ..Capabilities::default()
    });
    Some(found)
}

struct DeviceCode {
    device_code: String,
    user_code: String,
    verification_uri: String,
    interval: u64,
    expires_in: u64,
}

fn text_field(value: &Value, key: &str) -> Option<String> {
    Some(value.text(key).trim().to_string()).filter(|text| !text.is_empty())
}

fn integer(value: &Value, key: &str) -> Option<u64> {
    value
        .number(key)
        .filter(|n| n.fract() == 0.0 && *n >= 0.0)
        .map(|n| n as u64)
}

fn device(status: u16, body: &str) -> Result<DeviceCode, String> {
    let failed = || format!("GitHub refused the device sign-in (HTTP {status}); try again");
    if status != 200 {
        return Err(failed());
    }
    let value = parse(body).ok_or_else(failed)?;
    Ok(DeviceCode {
        device_code: text_field(&value, "device_code").ok_or_else(failed)?,
        user_code: text_field(&value, "user_code").ok_or_else(failed)?,
        verification_uri: text_field(&value, "verification_uri").ok_or_else(failed)?,
        interval: integer(&value, "interval").unwrap_or(5).max(1),
        expires_in: integer(&value, "expires_in").unwrap_or(900),
    })
}

enum Poll {
    Token(String),
    Pending,
    Slow(Option<u64>),
}

fn polled(status: u16, body: &str) -> Result<Poll, String> {
    let value = parse(body).unwrap_or(Value::Null);
    if let Some(token) = text_field(&value, "access_token") {
        return Ok(Poll::Token(token));
    }
    match value.text("error") {
        "authorization_pending" => Ok(Poll::Pending),
        "slow_down" => Ok(Poll::Slow(integer(&value, "interval"))),
        "" => Err(format!("GitHub sign-in failed (HTTP {status}); try again")),
        error => Err(text_field(&value, "error_description").unwrap_or_else(|| error.to_string())),
    }
}

fn wait(ctx: &Ctx, code: &DeviceCode) -> Result<String, String> {
    let body = form(&[
        ("client_id", ctx.settings.get("client_id")),
        ("device_code", &code.device_code),
        ("grant_type", GRANT),
    ]);
    let headers = vec![
        pair("content-type", "application/x-www-form-urlencoded"),
        pair("accept", "application/json"),
    ];
    let mut pause = (code.interval * 6).div_ceil(5);
    let (mut slowed, mut waited) = (0, 0);
    loop {
        if waited >= code.expires_in {
            return Err(
                "the GitHub code expired before it was approved; sign in again".to_string(),
            );
        }
        ctx.clock.sleep(pause);
        waited += pause;
        let Ok(reached) = ctx
            .http
            .post(ctx.settings.get("token_url"), &headers, &body)
        else {
            continue;
        };
        match polled(reached.status, &reached.body)? {
            Poll::Token(token) => return Ok(token),
            Poll::Pending => {}
            Poll::Slow(interval) => {
                slowed += 1;
                pause = (interval.unwrap_or(code.interval) + 5 * slowed).min(MAX_INTERVAL);
            }
        }
    }
}

fn api_base(ctx: &Ctx, status: u16, body: &str) -> Result<String, String> {
    if [401, 403, 404].contains(&status) {
        return Err("this GitHub account has no Copilot subscription; subscribe or use a token with Copilot access".to_string());
    }
    if status != 200 {
        return Err(format!(
            "GitHub returned HTTP {status} for the Copilot user; try again"
        ));
    }
    let value = parse(body).ok_or("invalid Copilot user response; try again")?;
    let api = value.at("endpoints").text("api").trim_end_matches('/');
    Ok(if api.starts_with("https://") {
        api.to_string()
    } else {
        ctx.settings.get("api").to_string()
    })
}

impl Provider for Copilot {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "GitHub Copilot Subscription",
            label: "GitHub Copilot",
            access: Access::Code,
            rank: 50,
            window: 131_072,
            framing: Framing::Sse,
            owns: Vec::new(),
            serves_all: false,
            aliases: Vec::new(),
            tier_models: vec![
                ("main", "claude-opus-5.5"),
                ("plan", "claude-opus-5.5"),
                ("explore", "gpt-6-luna"),
                ("small", "gpt-6-luna"),
            ],
            prices: merge(vec![
                openai(),
                sdk::price::Prices(vec![dated("gpt-5.6-sol", vec![always(sol_promotion())])]),
                short_writes(anthropic()),
                vertex(),
            ]),
            price_prefixes: Vec::new(),
            price_date: PRICE_DATE,
            later_discount: None,
            search_price: None,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        &SETTINGS
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        let token = config.access_token();
        if token.is_empty() || token.chars().any(char::is_whitespace) {
            return Err("GitHub token is empty or contains whitespace; paste it again".to_string());
        }
        if token.starts_with("ghp_") {
            return Err("classic personal access tokens (ghp_) do not work with Copilot; sign in, or use a fine-grained token with the Copilot Requests permission".to_string());
        }
        Ok(())
    }

    fn base(&self, ctx: &Ctx, _config: &Config) -> String {
        ctx.settings.get("api").to_string()
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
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

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, String> {
        encode_with(&CopilotHooks { ctx }, input, ctx.random)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, answer: &Refused) -> Refusal {
        classify_with(refused, answer)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Option<Call> {
        Some(get(
            config,
            ctx.settings.get("api"),
            self.headers(ctx, config),
            "/models",
        ))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        let models = items(value, "data")?.iter().filter_map(model_of).collect();
        Ok(Page { models, next: None })
    }

    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        let headers = user_headers(ctx, config.access_token());
        Some(Call {
            url: ctx.settings.get("user_url").to_string(),
            headers,
            body: None,
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        crate::wires::expect_object(value, "the Copilot user")?;
        let resets = instant(value.at("quota_reset_date_utc"))
            .or_else(|| instant(value.at("quota_reset_date")));
        let mut found = Vec::new();
        for (id, [en, es, pt]) in QUOTAS {
            let entry = value.at("quota_snapshots").at(id);
            let Some(remaining) = number(entry.at("percent_remaining")) else {
                continue;
            };
            if entry.at("unlimited") == &Value::Bool(true) {
                continue;
            }
            found.push(monthly(window(
                id,
                pick(language, en, es, pt),
                100.0 - remaining,
                resets.clone(),
            )));
        }
        Ok(Plan {
            plan: titled(value.at("copilot_plan")),
            windows: found,
        })
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        let settings = ctx.settings;
        let headers = vec![
            pair("content-type", "application/x-www-form-urlencoded"),
            pair("accept", "application/json"),
        ];
        let body = form(&[
            ("client_id", settings.get("client_id")),
            ("scope", settings.get("scopes")),
        ]);
        let reached = ctx
            .http
            .post(settings.get("device_code_url"), &headers, &body)?;
        let code = device(reached.status, &reached.body)?;
        ctx.browser
            .open(&code.verification_uri, Some(&code.user_code))?;
        let token = wait(ctx, &code)?;
        let user = ctx
            .http
            .get(settings.get("user_url"), &user_headers(ctx, &token))?;
        let base_url = api_base(ctx, user.status, &user.body)?;
        let auth = Tokens {
            access_token: token,
            ..Tokens::default()
        };
        Ok(Config {
            auth: Some(auth),
            base_url,
            ..Config::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Copilot, ID};
    use crate::jv::Jv;
    use crate::support::host::{Env, FakeHost, encode, header, model_of as modeled, turn_of};
    use crate::wires::testing::{assistant, call, result, text, user};
    use json::Value;
    use sdk::{Cache, Capabilities, Config, Intent, Model, Provider, Tokens, Turn};

    fn signed_config() -> Config {
        Config {
            auth: Some(Tokens {
                access_token: "gho_x".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        }
    }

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

    fn levels(each: &[&str]) -> Vec<String> {
        each.iter().map(|level| (*level).to_string()).collect()
    }

    #[test]
    fn claude_through_copilot_marks_the_system_the_tools_and_the_conversation_unless_asked_not_to()
    {
        let tool = sdk::Tool {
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

    fn listed(page: &str) -> Vec<Model> {
        let env = Env::new(Copilot.settings(), FakeHost::default());
        Copilot
            .page(
                &env.ctx(),
                &Config::default(),
                &json::parse(page).unwrap_or(Value::Null),
            )
            .unwrap_or_default()
            .models
    }

    #[test]
    fn an_entry_gives_its_window_limits_effort_and_apis() {
        let entry = r#"{"data":[{"id":"gpt-5","name":"GPT-5","model_picker_enabled":true,"capabilities":{"type":"chat","limits":{"max_context_window_tokens":400000,"max_output_tokens":128000},"supports":{"tool_calls":true,"reasoning_effort":["low","medium","high"]}},"supported_endpoints":["/chat/completions","/responses"]}]}"#;
        let found = listed(entry)
            .pop()
            .unwrap_or_else(|| Model::new("", "", ""));
        assert_eq!(
            (found.id.as_str(), found.label.as_str(), found.window),
            ("copilot-subscription:gpt-5", "GPT-5", Some(400_000))
        );
        let caps = found.capabilities.unwrap_or_default();
        assert!(caps.reasoning);
        assert_eq!(
            (caps.max_output_tokens, caps.reasoning_levels.len()),
            (Some(128_000), 3)
        );
        assert_eq!(caps.endpoints, levels(&["/chat/completions", "/responses"]));
    }

    #[test]
    fn the_picker_hides_custom_disabled_and_non_chat_models() {
        let hidden = r#"{"data":[{"id":"c","custom_model":true},{"id":"d","model_picker_enabled":false,"policy":{"state":"unconfigured"}},{"id":"e","capabilities":{"type":"embeddings"}},{"id":""}]}"#;
        assert!(listed(hidden).is_empty());
        let enabled = listed(
            r#"{"data":[{"id":"o","model_picker_enabled":false,"policy":{"state":"enabled"}}]}"#,
        );
        assert_eq!(
            enabled
                .iter()
                .map(|model| model.label.as_str())
                .collect::<Vec<_>>(),
            vec!["o"]
        );
        let page = listed(
            r#"{"data":[{"id":"claude-sonnet-4.5","name":"Claude Sonnet 4.5"},{"id":"x","custom_model":true}]}"#,
        );
        assert_eq!(
            page.iter()
                .map(|model| model.id.as_str())
                .collect::<Vec<_>>(),
            vec!["copilot-subscription:claude-sonnet-4.5"]
        );
    }

    #[test]
    fn limited_quotas_are_used_percent_and_unlimited_ones_are_skipped() {
        let value = json::parse(r#"{"copilot_plan":"individual_pro","quota_reset_date":"2026-12-01","quota_snapshots":{"premium_interactions":{"entitlement":300,"percent_remaining":62.5,"unlimited":false},"chat":{"entitlement":0,"percent_remaining":100,"unlimited":true},"completions":{"percent_remaining":100.0,"unlimited":false}}}"#).unwrap_or(Value::Null);
        let env = Env::new(Copilot.settings(), FakeHost::default());
        let usage = Copilot
            .windows(&env.ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan.as_deref(), Some("Individual pro"));
        let shown: Vec<_> = usage
            .windows
            .iter()
            .map(|w| {
                (
                    w.id.as_str(),
                    w.label.as_str(),
                    w.used_percent,
                    w.resets_at.as_deref(),
                )
            })
            .collect();
        let reset = Some("2026-12-01T00:00:00Z");
        assert_eq!(
            shown,
            vec![
                ("premium_interactions", "Requisições premium", 37.5, reset),
                ("completions", "Autocompletar", 0.0, reset)
            ]
        );
        assert_eq!(
            usage.windows[0].starts_at.as_deref(),
            Some("2026-11-01T00:00:00Z")
        );
        let none = json::parse(r#"{"quota_reset_date_utc":"2026-12-01T00:00:00.000Z","quota_reset_date":"2026-11-30"}"#).unwrap_or(Value::Null);
        let empty = Copilot
            .windows(&env.ctx(), &none, "pt-BR")
            .unwrap_or_default();
        assert!(empty.windows.is_empty() && empty.plan.is_none());
        assert!(
            Copilot
                .windows(&env.ctx(), &Value::String("x".to_string()), "pt-BR")
                .is_err()
        );
    }

    #[test]
    fn a_classic_token_is_refused_and_a_fine_grained_one_is_taken() {
        let token = |text: &str| Config {
            auth: Some(Tokens {
                access_token: text.to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert!(Copilot.check(&token("gho_abc")).is_ok());
        assert!(Copilot.check(&token("ghp_classic")).is_err());
        assert!(Copilot.check(&token("")).is_err());
        assert!(Copilot.check(&token("a b")).is_err());
    }

    fn code(interval: u64, expires: u64) -> String {
        format!(
            r#"{{"device_code":"dc","user_code":"AB12-CD34","verification_uri":"https://github.com/login/device","interval":{interval},"expires_in":{expires}}}"#
        )
    }

    fn signed(replies: &[(u16, &str)]) -> (Result<Config, String>, Env) {
        let host = replies
            .iter()
            .fold(FakeHost::default(), |host, (status, body)| {
                host.reply(*status, body)
            });
        let env = Env::new(Copilot.settings(), host);
        (Copilot.sign_in(&env.ctx()), env)
    }

    #[test]
    fn the_device_flow_waits_for_approval_and_finds_the_account_api() {
        let (config, env) = signed(&[
            (200, &code(5, 900)),
            (200, r#"{"error":"authorization_pending"}"#),
            (200, r#"{"error":"slow_down","interval":10}"#),
            (200, r#"{"access_token":"gho_new","token_type":"bearer"}"#),
            (
                200,
                r#"{"login":"u","endpoints":{"api":"https://api.individual.githubcopilot.com"}}"#,
            ),
        ]);
        let config = config.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            *env.host.opened.borrow(),
            vec![(
                "https://github.com/login/device".to_string(),
                Some("AB12-CD34".to_string())
            )]
        );
        assert_eq!(*env.host.waits.borrow(), vec![6, 6, 15]);
        assert_eq!(
            (config.access_token(), config.base_url.as_str()),
            ("gho_new", "https://api.individual.githubcopilot.com")
        );
        let sent = env.host.sent.borrow();
        assert_eq!(
            sent[0].body,
            "client_id=Ov23ctDVkRmgkPke0Mmm&scope=read%3Auser"
        );
        assert!(
            sent[1]
                .body
                .ends_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code")
        );
        assert_eq!(
            (sent[4].method, sent[4].url.as_str()),
            ("GET", "https://api.github.com/copilot_internal/user")
        );
    }

    #[test]
    fn pacing_follows_the_copilot_cli() {
        let (config, env) = signed(&[
            (200, &code(5, 900)),
            (200, r#"{"error":"slow_down","interval":10}"#),
            (200, r#"{"error":"slow_down"}"#),
            (200, r#"{"error":"slow_down","interval":58}"#),
            (200, r#"{"access_token":"gho_1"}"#),
            (200, r#"{"login":"u"}"#),
        ]);
        assert!(config.is_ok());
        assert_eq!(*env.host.waits.borrow(), vec![6, 15, 15, 60]);
    }

    #[test]
    fn a_refused_or_expired_code_ends_the_sign_in_and_a_bad_answer_is_an_error() {
        let denied = signed(&[
            (200, &code(5, 10)),
            (
                200,
                r#"{"error":"access_denied","error_description":"denied"}"#,
            ),
        ])
        .0;
        assert!(denied.is_err_and(|error| error.contains("denied")));
        let pending = (200, r#"{"error":"authorization_pending"}"#);
        let expired = signed(&[(200, &code(5, 10)), pending, pending]).0;
        assert!(expired.is_err_and(|error| error.contains("expired")));
        assert!(signed(&[(400, &code(5, 899))]).0.is_err());
        assert!(signed(&[(200, "{}")]).0.is_err());
        assert!(signed(&[(200, &code(5, 900)), (500, "")]).0.is_err());
    }

    #[test]
    fn the_api_base_comes_from_the_copilot_user() {
        let base = |user: (u16, &str)| {
            signed(&[
                (200, &code(5, 900)),
                (200, r#"{"access_token":"gho_1"}"#),
                user,
            ])
            .0
            .map(|config| config.base_url)
        };
        assert_eq!(
            base((
                200,
                r#"{"endpoints":{"api":"https://api.business.githubcopilot.com/"}}"#
            )),
            Ok("https://api.business.githubcopilot.com".to_string())
        );
        assert_eq!(
            base((200, r#"{"login":"u"}"#)),
            Ok("https://api.githubcopilot.com".to_string())
        );
        assert_eq!(
            base((200, r#"{"endpoints":{"api":"http://evil"}}"#)),
            Ok("https://api.githubcopilot.com".to_string())
        );
        assert!(base((404, "")).is_err_and(|error| error.contains("no Copilot subscription")));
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
