use crate::jv::{Jv, Jx};
use crate::obj;
use crate::prices::anthropic::{ANTHROPIC_PRICE_DATE, anthropic};
use crate::support::flow::{self, Browser};
use crate::support::limits::{instant, lasting, number, spanned, window};
use crate::support::oauth::{self, Reply};
use crate::support::{
    EFFORTS, bearer, cache_ttl, get, items, pair, reasoning, refreshable, with_accept_json,
};
use crate::wires::catalog::{DEFAULT_FIELDS, model};
use crate::wires::common::{chosen, output_limit, unoffered};
use crate::wires::messages::{self, cache_marks};
use crate::wires::{Hooks, Wire, classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Capabilities, Config, Ctx, EncodeInput, Event, Form, Frame, Framing, Info, Kind,
    Model, Page, Plan, PlanLimits, Pricing, Provider, Refusal, Refused, Request, Routing, Session,
    Setting, State, TokenAnswer, Tokens, Turn,
};

pub const ID: &str = "claude-subscription";
const IDENTITY: &str = "You are Claude Code, Anthropic's official CLI for Claude.";
const WINDOWS: [(&str, &str, i64); 4] = [
    ("five_hour", "", 18_000),
    ("seven_day", "", 604_800),
    ("seven_day_opus", "Opus", 604_800),
    ("seven_day_sonnet", "Sonnet", 604_800),
];
const FILTERING_SEARCH: [&str; 8] = [
    "fable",
    "mythos",
    "opus-5",
    "opus-4-8",
    "opus-4-7",
    "opus-4-6",
    "sonnet-5",
    "sonnet-4-6",
];

const fn setting(key: &'static str, default: &'static str, description: &'static str) -> Setting {
    Setting {
        key,
        default,
        description,
    }
}

const SETTINGS: [Setting; 17] = [
    setting(
        "client_id",
        "9d1c250a-e61b-44d9-88ed-5944d1962f5e",
        "The OAuth client id",
    ),
    setting(
        "anthropic_beta",
        "claude-code-20250219,oauth-2025-04-20",
        "The beta flags sent with the subscription",
    ),
    setting(
        "client_platform",
        "claude_code_cli",
        "The client platform sent",
    ),
    setting("client_version", "2.1.330", "The client version sent"),
    setting(
        "user_agent",
        "claude-cli/2.1.330 (external, cli)",
        "The user agent sent",
    ),
    setting(
        "authorize_url",
        "https://claude.com/cai/oauth/authorize",
        "Where the browser sign-in starts",
    ),
    setting(
        "token_url",
        "https://platform.claude.com/v1/oauth/token",
        "Where tokens are issued and renewed",
    ),
    setting("api", "https://api.anthropic.com/v1", "The model API"),
    setting("api_version", "2026-10-21", "The API version sent"),
    setting(
        "subscription_api_version",
        "2023-06-01",
        "The API version sent with the subscription",
    ),
    setting(
        "usage_url",
        "https://api.anthropic.com/api/oauth/usage",
        "Where the plan usage is read",
    ),
    setting(
        "scopes",
        "user:profile user:inference",
        "The OAuth scopes, separated by spaces",
    ),
    setting(
        "callback_port",
        "0",
        "The port the sign-in listens on (0 picks a free one)",
    ),
    setting(
        "callback_path",
        "/callback",
        "The path the sign-in returns to",
    ),
    setting(
        "fallback_models",
        "claude-opus-5-5 claude-sonnet-5-5 claude-haiku-5-5 claude-fable-5-1",
        "The models offered when the catalog cannot be read, separated by spaces",
    ),
    setting("cache_long", "1h", "The long prompt cache lifetime"),
    setting("cache_short", "5m", "The short prompt cache lifetime"),
];

pub struct Claude;

fn adaptive(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("claude-") else {
        return false;
    };
    let Some((family, version)) = rest.split_once('-') else {
        return false;
    };
    let digit_then_end = |text: &str, from: u8, to: u8| {
        let mut chars = text.bytes();
        chars
            .next()
            .is_some_and(|first| (from..=to).contains(&first))
            && matches!(text.as_bytes().get(1), None | Some(b'-'))
    };
    match family {
        "opus" | "sonnet" if version.starts_with("4-") => digit_then_end(&version[2..], b'6', b'9'),
        "opus" | "sonnet" | "haiku" => digit_then_end(version, b'5', b'9'),
        _ => false,
    }
}

fn dialed(name: &str) -> bool {
    adaptive(name) || name.starts_with("claude-opus-4-5")
}

fn search_tool(name: &str) -> Value {
    let filtering = FILTERING_SEARCH.iter().any(|family| name.contains(family));
    let kind = if filtering {
        "web_search_20260209"
    } else {
        "web_search_20250305"
    };
    obj! { "type" => kind, "name" => "web_search" }
}

fn thinking(body: &mut Value, model: Option<&Model>, effort: &str) -> Result<(), String> {
    let caps = chosen(model, body);
    let name = body.text("model").to_string();
    let thinks = adaptive(&name) || caps.is_some_and(|caps| caps.adaptive_thinking);
    if !thinks && !name.starts_with("claude-opus-4-5") {
        return Ok(());
    }
    if unoffered(caps, effort) {
        return Err(format!(
            "model {name} does not support effort {effort}; pick one the model lists"
        ));
    }
    body.set("output_config", obj! { "effort" => effort });
    if thinks {
        body.set("thinking", obj! { "type" => "adaptive" });
    }
    Ok(())
}

struct ClaudeHooks<'a, 'b> {
    ctx: &'a Ctx<'b>,
}

impl Hooks for ClaudeHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::Messages
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/messages".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Claude.headers(self.ctx, config)
    }

    fn shape(
        &self,
        model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        turn: &Turn,
    ) -> Result<(), String> {
        let mut system = vec![obj! { "type" => "text", "text" => IDENTITY }];
        system.extend(body.list("system").iter().cloned());
        body.set("system", Value::Array(system));
        let settings = self.ctx.settings;
        let mark = cache_ttl(
            turn,
            settings.get("cache_long"),
            settings.get("cache_short"),
        )
        .map(|ttl| obj! { "type" => "ephemeral", "ttl" => ttl });
        cache_marks(body, mark.as_ref());
        body.set("max_tokens", output_limit(model, body).jx());
        body.remove("thinking");
        body.remove("output_config");
        thinking(body, model, effort)
    }

    fn bind(&self, config: &Config, mut body: Value) -> Value {
        if !config.keyed() || body.at("system").as_array().is_none() {
            return body;
        }
        let kept: Vec<Value> = body
            .list("system")
            .iter()
            .filter(|block| block.text("text") != IDENTITY)
            .cloned()
            .collect();
        if kept.is_empty() {
            body.remove("system");
        } else {
            body.set("system", Value::Array(kept));
        }
        body
    }

    fn web_search(&self, model: &str) -> Option<Value> {
        Some(search_tool(model))
    }
}

fn refused(status: u16, text: &str) -> Refusal {
    let found = messages::classify(status, text);
    let side = crate::jv::parse(text)
        .is_some_and(|value| value.at("error").text("type") == "permission_error");
    if side {
        Refusal::new(Kind::Provider, found.message)
    } else {
        found
    }
}

fn account_email(body: &str) -> Option<String> {
    let value = crate::jv::parse(body)?;
    value
        .at("account")
        .get("email_address")
        .and_then(Value::as_str)
        .map(str::to_string)
}

impl Claude {
    fn request(&self, ctx: &Ctx, pairs: &[(&str, &str)]) -> Form {
        let mut body: Vec<(String, Value)> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.jx()))
            .collect();
        body.push(("client_id".to_string(), ctx.settings.get("client_id").jx()));
        oauth::json_request(ctx.settings.get("token_url"), Value::Object(body))
    }

    fn authorize(&self, ctx: &Ctx, challenge: &str, state: &str, redirect: &str) -> String {
        let query = oauth::form(&[
            ("code", "true"),
            ("client_id", ctx.settings.get("client_id")),
            ("response_type", "code"),
            ("redirect_uri", redirect),
            ("scope", ctx.settings.get("scopes")),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
            ("state", state),
        ]);
        format!("{}?{query}", ctx.settings.get("authorize_url"))
    }
}

impl Provider for Claude {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Claude Subscription",
            label: "Claude",
            access: Access::Browser,
            rank: 20,
            window: 200_000,
            framing: Framing::Sse,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        &SETTINGS
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        if config.keyed() {
            return Ok(());
        }
        refreshable(config).map(|_| ())
    }

    fn base(&self, ctx: &Ctx, _config: &Config) -> String {
        ctx.settings.get("api").to_string()
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        let settings = ctx.settings;
        let mut sent = vec![pair("accept", "text/event-stream")];
        if config.keyed() {
            sent.push(bearer(&config.api_key));
            sent.push(pair("anthropic-version", settings.get("api_version")));
            if !config.account().is_empty() {
                sent.push(pair("anthropic-workspace-id", config.account()));
            }
        } else if config.auth.is_some() {
            sent.extend([
                bearer(config.access_token()),
                pair(
                    "anthropic-version",
                    settings.get("subscription_api_version"),
                ),
                pair("anthropic-beta", settings.get("anthropic_beta")),
                pair("anthropic-dangerous-direct-browser-access", "true"),
                pair("anthropic-client-platform", settings.get("client_platform")),
                pair("anthropic-client-version", settings.get("client_version")),
                pair("x-app", "cli"),
                pair("user-agent", settings.get("user_agent")),
            ]);
        }
        sent
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(&ClaudeHooks { ctx }, input, ctx.random)?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused_answer: &Refused) -> Refusal {
        classify_with(refused, refused_answer)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Option<Call> {
        let headers = self.headers(ctx, config);
        Some(get(
            config,
            ctx.settings.get("api"),
            headers,
            "/models?limit=1000",
        ))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        let models = items(value, "data")?
            .iter()
            .filter_map(|item| model(ID, item, &DEFAULT_FIELDS))
            .map(|mut found| {
                reasoning(&mut found, true);
                found
            })
            .collect();
        Ok(Page { models, next: None })
    }

    fn finish(&self, ctx: &Ctx, _config: &Config, models: Vec<Model>) -> Vec<Model> {
        if !models.is_empty() {
            return models;
        }
        ctx.settings
            .words("fallback_models")
            .iter()
            .map(|id| {
                let mut fallback = Model::new(ID, id, id);
                if dialed(id) {
                    let levels = EFFORTS.iter().map(|level| (*level).to_string()).collect();
                    fallback.capabilities = Some(Capabilities {
                        reasoning_levels: levels,
                        ..Capabilities::default()
                    });
                }
                fallback
            })
            .collect()
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        let authorize = |challenge: &str, state: &str, redirect: &str| {
            self.authorize(ctx, challenge, state, redirect)
        };
        let exchange = |code: &str, state: &str, verifier: &str, redirect: &str| {
            self.request(
                ctx,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", code),
                    ("code_verifier", verifier),
                    ("redirect_uri", redirect),
                    ("state", state),
                ],
            )
        };
        let tokens = |answer: &TokenAnswer| self.tokens(ctx, answer);
        let flow = Browser {
            state_bytes: 32,
            authorize: &authorize,
            exchange: &exchange,
            tokens: &tokens,
        };
        let auth = flow::browser(ctx, &flow)?;
        Ok(Config {
            auth: Some(auth),
            ..Config::default()
        })
    }

    fn routing(&self) -> Routing {
        Routing {
            owns: vec!["claude-"],
            serves_all: false,
            aliases: vec![
                ("sonnet", "claude-sonnet-5-5"),
                ("opus", "claude-opus-5-5"),
                ("haiku", "claude-haiku-5-5"),
            ],
            tier_models: vec![
                ("main", "claude-opus-5-5"),
                ("plan", "claude-opus-5-5"),
                ("explore", "claude-haiku-5-5"),
                ("small", "claude-haiku-5-5"),
                ("background", "claude-haiku-5-5"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: anthropic(),
            prefixes: Vec::new(),
            date: ANTHROPIC_PRICE_DATE,
            later_discount: Some(0.5),
            search_price: Some(0.01),
        }
    }

    fn session(&self) -> Option<&dyn Session> {
        Some(self)
    }

    fn plan_limits(&self) -> Option<&dyn PlanLimits> {
        Some(self)
    }
}

impl Session for Claude {
    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        if previous.refresh_token.is_empty() {
            return None;
        }
        Some(self.request(
            ctx,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &previous.refresh_token),
            ],
        ))
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        oauth::standard(&Reply {
            status: answer.status,
            body: answer.body,
            previous: answer.previous,
            email: account_email(answer.body),
            now_ms: answer.now_ms,
        })
    }
}

impl PlanLimits for Claude {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        if config.keyed() {
            return None;
        }
        let headers = with_accept_json(self.headers(ctx, config));
        Some(Call {
            url: ctx.settings.get("usage_url").to_string(),
            headers,
            body: None,
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        crate::wires::expect_object(value, "Claude usage")?;
        let mut found = Vec::new();
        for (id, family, length) in WINDOWS {
            let entry = value.at(id);
            let Some(used) = number(entry.at("utilization")) else {
                continue;
            };
            let shown = spanned(length, language);
            let label = if family.is_empty() {
                shown
            } else {
                format!("{shown} ({family})")
            };
            found.push(lasting(
                window(id, &label, used, instant(entry.at("resets_at"))),
                length,
            ));
        }
        Ok(Plan {
            plan: None,
            windows: found,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Claude, ID, IDENTITY};
    use crate::jv::Jv;
    use crate::support::host::{
        Env, FakeHost, classified, encode, header, keyed, model_of, subscription, turn_of,
    };
    use crate::wires::testing::read_tool;
    use json::Value;
    use sdk::{
        Cache, Capabilities, Config, Intent, Kind, PlanLimits, Provider, Refusal, Session, Tokens,
        Turn,
    };

    fn env() -> Env {
        Env::new(Claude.settings(), FakeHost::default())
    }

    #[test]
    fn the_refresh_sends_the_refresh_token_with_the_client_and_needs_one() {
        let previous = Tokens {
            access_token: "a".to_string(),
            refresh_token: "r0".to_string(),
            ..Tokens::default()
        };
        let env = env();
        let form = Claude
            .refresh(&env.ctx(), &previous)
            .unwrap_or_else(|| panic!("no form"));
        assert_eq!(form.url, env.settings.get("token_url"));
        assert!(form.body.contains("\"grant_type\":\"refresh_token\""));
        assert!(form.body.contains("\"refresh_token\":\"r0\""));
        assert!(form.body.contains("\"client_id\""));
        assert!(Claude.refresh(&env.ctx(), &Tokens::default()).is_none());
        assert!(Claude.session().is_some());
    }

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

    fn thought(
        model: &str,
        effort: &str,
        chosen: Option<&sdk::Model>,
    ) -> Result<Value, sdk::Refusal> {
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
                r#"{"type":"adaptive"}"#,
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
        assert_eq!(low.at("thinking").to_json(), r#"{"type":"adaptive"}"#);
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
    fn the_fallback_catalog_needs_a_valid_empty_answer_and_offers_efforts_only_where_claude_takes_them()
     {
        let env = env();
        let ctx = env.ctx();
        let page = Claude
            .page(
                &ctx,
                &subscription(),
                &json::parse(r#"{"data":[]}"#).unwrap_or(Value::Null),
            )
            .unwrap_or_default();
        let models = Claude.finish(&ctx, &subscription(), page.models);
        let listed: Vec<(String, usize)> = models
            .iter()
            .map(|m| {
                (
                    m.id.clone(),
                    m.capabilities
                        .as_ref()
                        .map_or(0, |c| c.reasoning_levels.len()),
                )
            })
            .collect();
        assert_eq!(
            listed,
            vec![
                ("claude-subscription:claude-opus-5-5".to_string(), 5),
                ("claude-subscription:claude-sonnet-5-5".to_string(), 5),
                ("claude-subscription:claude-haiku-5-5".to_string(), 5),
                ("claude-subscription:claude-fable-5-1".to_string(), 0),
            ]
        );
        assert!(
            Claude
                .page(&ctx, &subscription(), &Value::Object(Vec::new()))
                .is_err()
        );
    }

    #[test]
    fn each_window_with_a_utilization_is_kept_and_nulls_are_skipped() {
        let value = json::parse(r#"{"five_hour":{"utilization":42.0,"resets_at":"2026-11-23T18:00:00.123+00:00"},"seven_day":{"utilization":10,"resets_at":null},"seven_day_opus":null,"seven_day_sonnet":{"utilization":null,"resets_at":"2026-11-28T00:00:00+00:00"},"extra_usage":{"is_enabled":false}}"#).unwrap_or(Value::Null);
        let env = env();
        let usage = Claude
            .windows(&env.ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan, None);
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
        assert_eq!(
            shown,
            vec![
                (
                    "five_hour",
                    "Sessão (5 h)",
                    42.0,
                    Some("2026-11-23T18:00:00.123Z")
                ),
                ("seven_day", "Semana", 10.0, None)
            ]
        );
        assert_eq!(
            usage.windows[0].starts_at.as_deref(),
            Some("2026-11-23T13:00:00.123Z")
        );
        assert!(
            Claude
                .windows(&env.ctx(), &Value::Array(Vec::new()), "pt-BR")
                .is_err()
        );
    }

    #[test]
    fn the_usage_call_asks_for_json_with_the_subscription_token_and_an_api_key_asks_nothing() {
        let env = env();
        let call = Claude
            .limits(&env.ctx(), &subscription())
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://api.anthropic.com/api/oauth/usage");
        assert_eq!(
            header(&call.headers, "authorization"),
            Some("Bearer access-1")
        );
        assert_eq!(header(&call.headers, "accept"), Some("application/json"));
        assert!(
            header(&call.headers, "anthropic-beta")
                .is_some_and(|beta| beta.contains("oauth-2025-04-20"))
        );
        assert!(
            Claude
                .limits(&env.ctx(), &keyed("sk-ant-api03-1"))
                .is_none()
        );
    }

    #[test]
    fn a_refused_side_call_tells_what_the_provider_said_and_only_a_lost_session_asks_to_sign_in() {
        let refused = |kind: &str, message: &str| {
            format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"{message}"}}}}"#)
        };
        let said = |status: u16, body: &str| classified(&Claude, status, body, &[]);
        assert_eq!(
            said(
                403,
                &refused(
                    "permission_error",
                    "OAuth token does not meet scope requirement user:profile"
                )
            ),
            Refusal::new(
                Kind::Provider,
                "OAuth token does not meet scope requirement user:profile"
            )
        );
        assert_eq!(
            said(403, &refused("authentication_error", "token revoked")),
            Refusal::new(Kind::Unauthorized, "token revoked")
        );
        assert_eq!(
            said(429, &refused("rate_limit_error", "slow down")),
            Refusal::new(Kind::Overloaded, "slow down")
        );
        assert_eq!(
            said(403, "\"blocked\""),
            Refusal::new(Kind::Unauthorized, "\"blocked\"")
        );
        assert_eq!(said(401, "{}"), Refusal::new(Kind::Unauthorized, "{}"));
        let headers = vec![("retry-after-ms".to_string(), "150".to_string())];
        let waited = classified(&Claude, 429, &refused("rate_limit_error", "wait"), &headers);
        assert_eq!(
            (waited.kind, waited.retry_after_ms),
            (Kind::Overloaded, Some(150))
        );
    }

    #[test]
    fn it_needs_both_tokens() {
        let only_access = Config {
            auth: Some(Tokens {
                access_token: "a".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert!(Claude.check(&only_access).is_err());
        assert!(Claude.check(&subscription()).is_ok());
        assert!(Claude.check(&keyed("sk-ant-api03-1")).is_ok());
    }

    #[test]
    fn the_browser_is_sent_with_the_profile_and_inference_scopes_and_the_code_is_exchanged_as_json_with_the_state()
     {
        let host = FakeHost::default()
            .reply(
                200,
                r#"{"access_token":"a","refresh_token":"r","expires_in":3600}"#,
            )
            .visit("/callback", "code=c&state=r2x32");
        let env = Env::new(Claude.settings(), host);
        let config = Claude.sign_in(&env.ctx()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.access_token(), "a");
        let url = env.host.opened.borrow()[0].0.clone();
        assert!(url.starts_with("https://claude.com/cai/oauth/authorize?code=true&client_id="));
        assert!(url.contains("scope=user%3Aprofile+user%3Ainference&"));
        let first = env.host.first();
        assert_eq!(first.url, "https://platform.claude.com/v1/oauth/token");
        let body = json::parse(&first.body).unwrap_or(Value::Null);
        assert_eq!(
            (
                body.text("state"),
                body.text("client_id"),
                body.text("code")
            ),
            ("r2x32", "9d1c250a-e61b-44d9-88ed-5944d1962f5e", "c")
        );
        assert_eq!(*env.host.answered.borrow(), vec!["done".to_string()]);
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

    #[test]
    fn each_api_key_lists_the_vendors_models_and_a_workspace_key_names_its_workspace() {
        let env = env();
        let call = Claude
            .catalog(&env.ctx(), &keyed("sk-ant-api03-1"), "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://api.anthropic.com/v1/models?limit=1000");
        assert_eq!(
            header(&call.headers, "authorization"),
            Some("Bearer sk-ant-api03-1")
        );
        let scoped = Config {
            api_key: "sk-ant-admin-1".to_string(),
            auth: Some(Tokens {
                access_token: "sk-ant-admin-1".to_string(),
                account_id: "wrkspc_1".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert_eq!(
            header(
                &Claude.headers(&env.ctx(), &scoped),
                "anthropic-workspace-id"
            ),
            Some("wrkspc_1")
        );
    }
}
