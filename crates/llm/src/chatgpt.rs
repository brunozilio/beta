use crate::jv::{Jv, Jx, parse};
use crate::obj;
use crate::prices::openai::{OPENAI_PRICE_DATE, openai};
use crate::support::flow::{self, Browser};
use crate::support::limits::{epoch, lasting, number, spanned, titled, window};
use crate::support::oauth::{self, Reply, claims, form, form_request, later};
use crate::support::{bearer, get, items, pair, reasoning, refreshable, with_accept_json};
use crate::wires::catalog::{Fields, levels, model};
use crate::wires::common::{chosen, tools_in_conversation, unoffered};
use crate::wires::responses::{self, cache_key};
use crate::wires::{Hooks, Wire, classify_with, encode_with, expect_object, frame_with};
use json::Value;
use sdk::{
    Access, Call, Capabilities, Config, Ctx, EncodeInput, Event, Form, Frame, Framing, Info, Model,
    Page, Plan, PlanLimits, Pricing, Provider, Refusal, Refused, Request, Routing, Session,
    Setting, State, TokenAnswer, Tokens, Turn,
};

pub const ID: &str = "openai-subscription";
const USAGE: &str = "/wham/usage";
const WINDOWS: [(&str, &str); 2] = [
    ("primary_window", "primary"),
    ("secondary_window", "secondary"),
];
const REASONING: [&str; 5] = ["o1", "o3", "o4", "gpt-5", "gpt-6"];
const LEVELS: [&str; 4] = ["low", "medium", "high", "xhigh"];
const NOT_CHAT: [&str; 11] = [
    "audio",
    "realtime",
    "tts",
    "transcribe",
    "image",
    "search",
    "embedding",
    "moderation",
    "instruct",
    "dall-e",
    "whisper",
];

const fn setting(key: &'static str, default: &'static str, description: &'static str) -> Setting {
    Setting {
        key,
        default,
        description,
    }
}

const SETTINGS: [Setting; 13] = [
    setting(
        "client_id",
        "app_EMoamEEZ73f0CkXaXp7hrann",
        "The OAuth client id",
    ),
    setting(
        "authorize_url",
        "https://auth.openai.com/oauth/authorize",
        "Where the browser sign-in starts",
    ),
    setting(
        "token_url",
        "https://auth.openai.com/oauth/token",
        "Where tokens are issued and renewed",
    ),
    setting("api", "https://chatgpt.com/backend-api", "The model API"),
    setting(
        "platform_api",
        "https://api.openai.com/v1",
        "The public API used with an API key",
    ),
    setting(
        "scopes",
        "openid profile email offline_access",
        "The OAuth scopes, separated by spaces",
    ),
    setting(
        "account_claim",
        "https://api.openai.com/auth",
        "The token claim that holds the account",
    ),
    setting(
        "callback_port",
        "1455",
        "The port the sign-in listens on (0 picks a free one)",
    ),
    setting(
        "callback_path",
        "/auth/callback",
        "The path the sign-in returns to",
    ),
    setting("originator", "codex_cli_rs", "The originator sent"),
    setting("version", "0.172.0", "The client version sent"),
    setting(
        "user_agent",
        "codex_cli_rs/0.172.0 (Mac OS 26.2.0; arm64) Apple_Terminal/464",
        "The user agent sent",
    ),
    setting(
        "instructions",
        "You are Codex, based on GPT-5. You are running as a coding agent in the Codex CLI on a user's computer.",
        "The instructions the subscription API expects first",
    ),
];

pub struct Chatgpt;

fn owned(slug: &str) -> bool {
    slug.starts_with("gpt-") || ["o1", "o3", "o4"].iter().any(|each| slug.starts_with(each))
}

fn reasons(slug: &str) -> bool {
    let lower = slug.to_lowercase();
    owned(slug) && REASONING.iter().any(|each| lower.starts_with(each))
}

fn levels_all() -> Vec<String> {
    LEVELS.iter().map(|level| (*level).to_string()).collect()
}

struct ChatgptHooks<'a, 'b> {
    ctx: &'a Ctx<'b>,
}

impl Hooks for ChatgptHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::Responses
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/responses".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Chatgpt.headers(self.ctx, config)
    }

    fn shape(
        &self,
        model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        turn: &Turn,
    ) -> Result<(), String> {
        cache_key(
            body,
            turn.intent
                .as_ref()
                .and_then(|intent| intent.key.as_deref()),
        );
        let opening = self.ctx.settings.get("instructions");
        let before = body.text("instructions").to_string();
        body.set("instructions", format!("{opening}\n\n{before}").jx());
        body.set("text", obj! { "verbosity" => "medium" });
        body.remove("parallel_tool_calls");
        body.remove("tool_choice");
        if let Some(Value::Array(tools)) = body.field_mut("tools") {
            for tool in tools.iter_mut().filter(|tool| tool.is_object()) {
                tool.remove("strict");
            }
        }
        let asked = if effort == "max" { "xhigh" } else { effort };
        if unoffered(chosen(model, body), asked) {
            return Err(format!(
                "model {} does not support reasoning effort {asked}; pick one the model lists",
                body.text("model")
            ));
        }
        body.set("reasoning", obj! { "effort" => asked, "summary" => "auto" });
        Ok(())
    }

    fn bind(&self, config: &Config, mut body: Value) -> Value {
        if !config.keyed() || body.at("instructions").as_str().is_none() {
            return body;
        }
        let opening = format!("{}\n\n", self.ctx.settings.get("instructions"));
        let kept = body
            .text("instructions")
            .strip_prefix(&opening)
            .map(str::to_string);
        if let Some(kept) = kept {
            body.set("instructions", kept.jx());
        }
        body
    }

    fn turn_headers(&self, _model: Option<&Model>, body: &Value) -> Vec<(String, String)> {
        match body.at("prompt_cache_key").as_str() {
            Some(key) => vec![pair("session_id", key)],
            None => Vec::new(),
        }
    }

    fn web_search(&self, _model: &str) -> Option<Value> {
        Some(obj! { "type" => "web_search" })
    }

    fn in_conversation(&self, model: &str) -> bool {
        tools_in_conversation(model)
    }
}

fn listed(item: &Value) -> Option<Model> {
    let id = item.text("id");
    if !owned(id) || NOT_CHAT.iter().any(|part| id.contains(part)) {
        return None;
    }
    let mut found = Model::new(ID, id, id);
    let thinks = reasons(id);
    found.capabilities = Some(Capabilities {
        reasoning: thinks,
        reasoning_levels: if thinks { levels_all() } else { Vec::new() },
        ..Capabilities::default()
    });
    Some(found)
}

fn limit(ctx: &Ctx, id: &str, entry: &Value, language: &str) -> Option<sdk::Window> {
    let used = number(entry.at("used_percent"))?;
    let whole = |key: &str| {
        number(entry.at(key))
            .filter(|n| n.fract() == 0.0)
            .map(|n| n as i64)
    };
    let seconds = whole("limit_window_seconds").filter(|n| *n > 0);
    let label = seconds.map_or_else(|| id.to_string(), |seconds| spanned(seconds, language));
    let resets = whole("reset_at").and_then(epoch).or_else(|| {
        whole("reset_after_seconds").and_then(|seconds| later(ctx.clock.now_ms(), seconds))
    });
    let shaped = window(id, &label, used, resets);
    Some(seconds.map_or(shaped.clone(), |seconds| lasting(shaped, seconds)))
}

fn account_in(ctx: &Ctx, jwt: &str) -> Option<String> {
    let found = claims(jwt)?;
    let text = |value: &Value| Some(value.as_text().trim().to_string()).filter(|t| !t.is_empty());
    text(
        found
            .at(ctx.settings.get("account_claim"))
            .at("chatgpt_account_id"),
    )
    .or_else(|| text(found.at("chatgpt_account_id")))
    .or_else(|| {
        found
            .list("organizations")
            .first()
            .and_then(|first| text(first.at("id")))
    })
}

impl Chatgpt {
    fn request(&self, ctx: &Ctx, pairs: &[(&str, &str)]) -> Form {
        let mut all = pairs.to_vec();
        all.push(("client_id", ctx.settings.get("client_id")));
        form_request(ctx.settings.get("token_url"), &all)
    }

    fn authorize(&self, ctx: &Ctx, challenge: &str, state: &str, redirect: &str) -> String {
        let settings = ctx.settings;
        let query = form(&[
            ("response_type", "code"),
            ("client_id", settings.get("client_id")),
            ("redirect_uri", redirect),
            ("scope", settings.get("scopes")),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
            ("state", state),
            ("id_token_add_organizations", "true"),
            ("codex_cli_simplified_flow", "true"),
            ("originator", settings.get("originator")),
        ]);
        format!("{}?{query}", settings.get("authorize_url"))
    }
}

impl Provider for Chatgpt {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "ChatGPT Subscription",
            label: "ChatGPT",
            access: Access::Browser,
            rank: 40,
            window: 400_000,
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
        if refreshable(config)?.account_id.is_empty() {
            return Err("ChatGPT account_id is missing; sign in again".to_string());
        }
        Ok(())
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        if config.keyed() {
            ctx.settings.get("platform_api").to_string()
        } else {
            format!("{}/codex", ctx.settings.get("api"))
        }
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        let settings = ctx.settings;
        let mut sent = vec![pair("accept", "text/event-stream")];
        if config.keyed() {
            sent.push(bearer(&config.api_key));
        } else if config.auth.is_some() {
            sent.extend([
                bearer(config.access_token()),
                pair("chatgpt-account-id", config.account()),
                pair("openai-beta", "responses=experimental"),
                pair("originator", settings.get("originator")),
                pair("version", settings.get("version")),
                pair("user-agent", settings.get("user_agent")),
            ]);
        }
        sent
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(&ChatgptHooks { ctx }, input, ctx.random)?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(responses::classify, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Option<Call> {
        let headers = self.headers(ctx, config);
        let settings = ctx.settings;
        if config.keyed() {
            return Some(get(
                config,
                settings.get("platform_api"),
                with_accept_json(headers),
                "/models",
            ));
        }
        let path = format!("/codex/models?client_version={}", settings.get("version"));
        Some(get(config, settings.get("api"), headers, &path))
    }

    fn page(&self, _ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String> {
        if config.keyed() {
            let models = items(value, "data")?.iter().filter_map(listed).collect();
            return Ok(Page { models, next: None });
        }
        let fields = Fields {
            id: "slug",
            window: "context_window",
        };
        let mut models = Vec::new();
        for item in items(value, "models")? {
            if item.text("visibility") == "hide" {
                continue;
            }
            let Some(mut found) = model(ID, item, &fields) else {
                continue;
            };
            let listed = !levels(item).is_empty();
            if !listed && reasons(found.bare_id()) {
                let caps = found.capabilities.get_or_insert_with(Default::default);
                caps.reasoning_levels = levels_all();
            }
            reasoning(&mut found, listed);
            models.push(found);
        }
        Ok(Page { models, next: None })
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        let authorize = |challenge: &str, state: &str, redirect: &str| {
            self.authorize(ctx, challenge, state, redirect)
        };
        let exchange = |code: &str, _state: &str, verifier: &str, redirect: &str| {
            self.request(
                ctx,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", code),
                    ("code_verifier", verifier),
                    ("redirect_uri", redirect),
                ],
            )
        };
        let tokens = |answer: &TokenAnswer| self.tokens(ctx, answer);
        let flow = Browser {
            state_bytes: 16,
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
            owns: vec!["gpt-", "o1", "o3", "o4"],
            serves_all: false,
            aliases: Vec::new(),
            tier_models: vec![
                ("main", "gpt-6.2-astra"),
                ("plan", "gpt-6.2-astra"),
                ("explore", "gpt-6-luna"),
                ("small", "gpt-6-luna"),
                ("background", "gpt-6-luna"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: openai(),
            prefixes: Vec::new(),
            date: OPENAI_PRICE_DATE,
            later_discount: None,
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

impl Session for Chatgpt {
    fn retries_after_refresh(&self, status: u16) -> bool {
        status == 401
    }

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

    fn tokens(&self, ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        let mut fresh = oauth::standard(&Reply {
            status: answer.status,
            body: answer.body,
            previous: answer.previous,
            email: None,
            now_ms: answer.now_ms,
        })?;
        let value = parse(answer.body).unwrap_or(Value::Null);
        let found = account_in(ctx, value.text("id_token"))
            .or_else(|| account_in(ctx, value.text("access_token")))
            .or_else(|| {
                answer
                    .previous
                    .map(|previous| previous.account_id.trim().to_string())
                    .filter(|id| !id.is_empty())
            })
            .ok_or("ChatGPT access token has no account id; sign in again")?;
        fresh.account_id = found;
        Ok(fresh)
    }
}

impl PlanLimits for Chatgpt {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        if config.keyed() {
            return None;
        }
        let headers = with_accept_json(self.headers(ctx, config));
        Some(get(config, ctx.settings.get("api"), headers, USAGE))
    }

    fn windows(&self, ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        expect_object(value, "ChatGPT usage")?;
        let found = WINDOWS
            .iter()
            .filter_map(|(key, id)| limit(ctx, id, value.at("rate_limit").at(key), language))
            .collect();
        Ok(Plan {
            plan: titled(value.at("plan_type")),
            windows: found,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Chatgpt, ID};
    use crate::jv::Jv;
    use crate::support::host::{
        Env, FakeHost, encode, header, keyed, model_of, subscription, turn_of,
    };
    use crate::wires::testing::{assistant, call, result, text, user};
    use json::Value;
    use sdk::{
        Cache, Capabilities, Config, Intent, PlanLimits, Provider, Session, TokenAnswer, Tokens,
        Turn,
    };

    const CODEX: &str = "You are Codex, based on GPT-5. You are running as a coding agent in the Codex CLI on a user's computer.";

    fn env() -> Env {
        Env::new(Chatgpt.settings(), FakeHost::default())
    }

    fn jwt(claims: &str) -> String {
        format!("h.{}.s", encoding::base64::encode_url(claims.as_bytes()))
    }

    fn answer(body: &str, previous: Option<&Tokens>) -> Result<Tokens, String> {
        Chatgpt.tokens(
            &env().ctx(),
            &TokenAnswer {
                status: 200,
                body,
                previous,
                now_ms: 0,
            },
        )
    }

    fn account_of(access: &str) -> Result<String, String> {
        let body = json::Value::Object(vec![
            (
                "access_token".to_string(),
                Value::String(access.to_string()),
            ),
            ("refresh_token".to_string(), Value::String("r".to_string())),
            ("expires_in".to_string(), Value::Number(3600.0)),
        ])
        .to_json();
        answer(&body, None).map(|tokens| tokens.account_id)
    }

    fn sent(turn: &Turn, config: &Config) -> sdk::Request {
        encode(&Chatgpt, &env(), turn, None, config).unwrap_or_else(|e| panic!("{e}"))
    }

    fn page(config: &Config, text: &str) -> Result<Vec<sdk::Model>, String> {
        let value = json::parse(text).unwrap_or(Value::Null);
        Chatgpt
            .page(&env().ctx(), config, &value)
            .map(|page| page.models)
    }

    fn levels(model: &sdk::Model) -> Vec<String> {
        model
            .capabilities
            .as_ref()
            .map(|caps| caps.reasoning_levels.clone())
            .unwrap_or_default()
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
    fn the_account_comes_from_any_of_the_three_claims() {
        let nested = jwt(r#"{"https://api.openai.com/auth":{"chatgpt_account_id":"a1"}}"#);
        assert_eq!(account_of(&nested), Ok("a1".to_string()));
        assert_eq!(
            account_of(&jwt(r#"{"chatgpt_account_id":"a2"}"#)),
            Ok("a2".to_string())
        );
        assert_eq!(
            account_of(&jwt(r#"{"organizations":[{"id":"a3"}]}"#)),
            Ok("a3".to_string())
        );
        assert!(account_of("not-a-jwt").is_err());
    }

    #[test]
    fn the_id_token_names_the_account_when_the_access_token_does_not() {
        let response = |claims: &str| {
            format!(
                r#"{{"access_token":"{}","id_token":"{}","refresh_token":"r","expires_in":3600}}"#,
                jwt("{}"),
                jwt(claims)
            )
        };
        let account = |claims: &str| answer(&response(claims), None).map(|t| t.account_id);
        assert_eq!(
            account(r#"{"https://api.openai.com/auth":{"chatgpt_account_id":"acct-id"}}"#),
            Ok("acct-id".to_string())
        );
        assert_eq!(
            account(r#"{"chatgpt_account_id":"acct-flat"}"#),
            Ok("acct-flat".to_string())
        );
        assert_eq!(
            account(r#"{"organizations":[{"id":"org-1"}]}"#),
            Ok("org-1".to_string())
        );
        assert!(account("{}").is_err());
    }

    #[test]
    fn a_refresh_keeps_the_account_and_token_the_answer_omits() {
        let previous = Tokens {
            access_token: "old".to_string(),
            refresh_token: "r0".to_string(),
            account_id: "acct".to_string(),
            ..Tokens::default()
        };
        let fresh = Chatgpt
            .tokens(
                &env().ctx(),
                &TokenAnswer {
                    status: 200,
                    body: r#"{"access_token":"new","expires_in":60}"#,
                    previous: Some(&previous),
                    now_ms: 1_795_000_000_000,
                },
            )
            .unwrap_or_default();
        assert_eq!(
            (fresh.refresh_token.as_str(), fresh.account_id.as_str()),
            ("r0", "acct")
        );
        assert_eq!(
            fresh
                .expires_at
                .as_deref()
                .and_then(crate::support::time::parse),
            Some(1_795_000_060_000)
        );
    }

    #[test]
    fn a_refused_refresh_is_an_authentication_failure() {
        let refused = Chatgpt.tokens(
            &env().ctx(),
            &TokenAnswer {
                status: 401,
                body: "{}",
                previous: None,
                now_ms: 0,
            },
        );
        assert!(refused.is_err());
        assert!(Chatgpt.retries_after_refresh(401));
        assert!(!Chatgpt.retries_after_refresh(403));
    }

    #[test]
    fn the_refresh_is_a_form_with_the_client() {
        let previous = Tokens {
            access_token: "a".to_string(),
            refresh_token: "r0".to_string(),
            ..Tokens::default()
        };
        let form = Chatgpt
            .refresh(&env().ctx(), &previous)
            .unwrap_or_else(|| panic!("no form"));
        assert_eq!(form.url, "https://auth.openai.com/oauth/token");
        assert_eq!(form.content_type, "application/x-www-form-urlencoded");
        assert!(form.body.contains("grant_type=refresh_token"));
        assert!(form.body.contains("refresh_token=r0"));
        assert!(form.body.contains("client_id=app_EMoamEEZ73f0CkXaXp7hrann"));
        let empty = Tokens::default();
        assert!(Chatgpt.refresh(&env().ctx(), &empty).is_none());
    }

    #[test]
    fn the_account_id_is_required() {
        let without = Config {
            auth: Some(Tokens {
                access_token: "a".to_string(),
                refresh_token: "r".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert!(Chatgpt.check(&without).is_err());
        assert!(Chatgpt.check(&subscription()).is_ok());
        assert!(Chatgpt.check(&keyed("sk-proj-1")).is_ok());
    }

    #[test]
    fn the_code_is_exchanged_with_a_form_without_state() {
        let tokens = format!(
            r#"{{"access_token":"{}","refresh_token":"r","expires_in":3600}}"#,
            jwt(r#"{"chatgpt_account_id":"acct"}"#)
        );
        let host = FakeHost::default()
            .reply(200, &tokens)
            .visit("/auth/callback", "code=c&state=r2x16");
        let env = Env::new(Chatgpt.settings(), host);
        let config = Chatgpt
            .sign_in(&env.ctx())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.account(), "acct");
        let opened = env.host.opened.borrow()[0].0.clone();
        assert!(opened.starts_with("https://auth.openai.com/oauth/authorize?"));
        assert!(opened.contains("originator=codex_cli_rs"));
        let first = env.host.first();
        assert_eq!(first.url, "https://auth.openai.com/oauth/token");
        assert!(
            first
                .body
                .contains("client_id=app_EMoamEEZ73f0CkXaXp7hrann")
        );
        assert!(!first.body.contains("state"));
        assert!(
            first
                .body
                .contains("redirect_uri=http%3A%2F%2Flocalhost%3A1455%2Fauth%2Fcallback")
        );
        assert_eq!(*env.host.answered.borrow(), vec!["done".to_string()]);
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
    fn the_catalog_reads_slugs_windows_and_levels_and_hides_hidden_models() {
        let config = subscription();
        let models = page(
            &config,
            r#"{"models":[{"slug":"gpt-test","display_name":"GPT Test","context_window":400000,"auto_compact_token_limit":272000,"effective_context_window_percent":95,"supported_reasoning_levels":[{"effort":"low"},{"effort":"high"}]},{"slug":"codex-auto-review","visibility":"hide"}]}"#,
        )
        .unwrap_or_default();
        assert_eq!(models.len(), 1);
        let first = &models[0];
        assert_eq!(first.id, "openai-subscription:gpt-test");
        assert_eq!(first.window, Some(400_000));
        let caps = first.capabilities.clone().unwrap_or_default();
        assert!(caps.reasoning);
        assert_eq!(caps.auto_compact_token_limit, Some(272_000));
        assert_eq!(caps.effective_context_window_percent, Some(95));
        assert_eq!(caps.reasoning_levels, vec!["low", "high"]);
        let call = Chatgpt
            .catalog(&env().ctx(), &config, "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(
            call.url,
            "https://chatgpt.com/backend-api/codex/models?client_version=0.172.0"
        );
        assert_eq!(
            header(&call.headers, "chatgpt-account-id"),
            Some("account-1")
        );
    }

    #[test]
    fn a_reasoning_family_without_listed_levels_offers_the_four_it_accepts() {
        let models = page(
            &subscription(),
            r#"{"models":[{"slug":"gpt-5.5"},{"slug":"gpt-4o"},{"slug":"codex-x"}]}"#,
        )
        .unwrap_or_default();
        let found: Vec<Vec<String>> = models.iter().map(levels).collect();
        let four: Vec<String> = ["low", "medium", "high", "xhigh"]
            .iter()
            .map(|level| (*level).to_string())
            .collect();
        assert_eq!(found, vec![four, Vec::new(), Vec::new()]);
        assert!(page(&subscription(), r#"{"data":[]}"#).is_err());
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
    fn both_windows_are_named_by_their_length_and_reset_at_their_epoch() {
        let value = json::parse(
            r#"{"plan_type":"pro","rate_limit":{"allowed":true,"primary_window":{"used_percent":42,"limit_window_seconds":18000,"reset_after_seconds":60,"reset_at":1795456800},"secondary_window":{"used_percent":10.5,"limit_window_seconds":604800,"reset_at":1795888800}}}"#,
        )
        .unwrap_or(Value::Null);
        let usage = Chatgpt
            .windows(&env().ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan.as_deref(), Some("Pro"));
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
                    "primary",
                    "Sessão (5 h)",
                    42.0,
                    Some("2026-11-23T18:00:00Z")
                ),
                ("secondary", "Semana", 10.5, Some("2026-11-28T18:00:00Z")),
            ]
        );
        assert_eq!(
            usage.windows[0].starts_at.as_deref(),
            Some("2026-11-23T13:00:00Z")
        );
    }

    #[test]
    fn a_missing_window_is_skipped_and_a_relative_reset_still_gives_an_instant() {
        let value = json::parse(
            r#"{"plan_type":null,"rate_limit":{"primary_window":{"used_percent":5,"limit_window_seconds":10800,"reset_after_seconds":30},"secondary_window":null}}"#,
        )
        .unwrap_or(Value::Null);
        let host = FakeHost::default().at(1_795_000_000_000);
        let env = Env::new(Chatgpt.settings(), host);
        let usage = Chatgpt
            .windows(&env.ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan, None);
        assert_eq!(usage.windows.len(), 1);
        assert_eq!(usage.windows[0].label, "3 h");
        assert!(usage.windows[0].resets_at.is_some());
        assert!(
            Chatgpt
                .windows(&env.ctx(), &Value::Array(Vec::new()), "en")
                .is_err()
        );
    }

    #[test]
    fn the_usage_call_carries_the_account_and_asks_for_json() {
        let env = env();
        let call = Chatgpt
            .limits(&env.ctx(), &subscription())
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://chatgpt.com/backend-api/wham/usage");
        assert_eq!(
            header(&call.headers, "chatgpt-account-id"),
            Some("account-1")
        );
        assert_eq!(header(&call.headers, "accept"), Some("application/json"));
        assert!(Chatgpt.limits(&env.ctx(), &keyed("sk-proj-1")).is_none());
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

    #[test]
    fn an_api_key_lists_the_vendors_chat_models() {
        let config = keyed("sk-proj-1");
        let call = Chatgpt
            .catalog(&env().ctx(), &config, "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://api.openai.com/v1/models");
        assert_eq!(
            header(&call.headers, "authorization"),
            Some("Bearer sk-proj-1")
        );
        let listed = r#"{"object":"list","data":[{"id":"gpt-6"},{"id":"o4-mini"},{"id":"text-embedding-3-large"},{"id":"gpt-realtime"},{"id":"dall-e-3"},{"id":"gpt-image-1"}]}"#;
        let ids: Vec<String> = page(&config, listed)
            .unwrap_or_default()
            .iter()
            .map(|model| model.bare_id().to_string())
            .collect();
        assert_eq!(ids, vec!["gpt-6", "o4-mini"]);
        assert!(page(&subscription(), listed).is_err());
    }
}
