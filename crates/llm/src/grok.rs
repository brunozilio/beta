use crate::jv::{Jv, parse};
use crate::obj;
use crate::prices::xai::{XAI_PRICE_DATE, XAI_SEARCH_PRICE, xai};
use crate::support::flow::post;
use crate::support::limits::{instant, number, pick, titled, window};
use crate::support::oauth::{self, Reply, form, form_request};
use crate::support::{bearer, get, integer, items, nearest, pair, refreshable, text_field};
use crate::wires::common::chosen;
use crate::wires::responses::{self, cache_key};
use crate::wires::{Hooks, Wire, classify_with, encode_with, expect_object, frame_with};
use json::Value;
use sdk::{
    Access, Call, Capabilities, Config, Ctx, EncodeInput, Event, Form, Frame, Framing, Info, Model,
    Page, Plan, PlanLimits, Pricing, Provider, Refusal, Refused, Request, Routing, Session,
    Setting, State, TokenAnswer, Tokens, Turn,
};

pub const ID: &str = "grok-subscription";
const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
const SKIPPED: [&str; 5] = ["imagine", "image", "embedding", "tts", "video"];
const MAX_INTERVAL: u64 = 60;
const WITH_EFFORT: [&str; 5] = [
    "grok-3-mini",
    "grok-4.20-multi-agent",
    "grok-4.3",
    "grok-4.5",
    "grok-4.6",
];
const EXTRA_HIGH: [&str; 1] = ["grok-4.6"];

const fn setting(key: &'static str, default: &'static str, description: &'static str) -> Setting {
    Setting {
        key,
        default,
        description,
    }
}

const SETTINGS: [Setting; 6] = [
    setting(
        "client_id",
        "b1a00492-073a-47ea-816f-4c329264a828",
        "The OAuth client id",
    ),
    setting(
        "device_code_url",
        "https://auth.x.ai/oauth2/device/code",
        "Where the device sign-in starts",
    ),
    setting(
        "token_url",
        "https://auth.x.ai/oauth2/token",
        "Where tokens are issued and renewed",
    ),
    setting("api", "https://api.x.ai/v1", "The model API"),
    setting(
        "usage_url",
        "https://cli-chat-proxy.grok.com/v1/billing?format=credits",
        "Where the plan usage is read",
    ),
    setting(
        "scopes",
        "openid profile email offline_access grok-cli:access api:access",
        "The OAuth scopes, separated by spaces",
    ),
];

pub struct Grok;

fn dials(id: &str) -> bool {
    let lower = id.to_lowercase();
    WITH_EFFORT.iter().any(|prefix| lower.starts_with(prefix))
}

fn known(id: &str) -> Vec<String> {
    let lower = id.to_lowercase();
    let extra = EXTRA_HIGH
        .iter()
        .any(|family| lower == *family || lower.starts_with(&format!("{family}-")));
    let found: &[&str] = if extra {
        &["low", "medium", "high", "xhigh"]
    } else {
        &["low", "medium", "high"]
    };
    found.iter().map(|level| (*level).to_string()).collect()
}

struct GrokHooks<'a, 'b> {
    ctx: &'a Ctx<'b>,
}

impl Hooks for GrokHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::Responses
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/responses".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Grok.headers(self.ctx, config)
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
        let name = body.text("model").to_string();
        let offered = chosen(model, body)
            .filter(|caps| caps.reasoning)
            .map(|caps| caps.reasoning_levels.clone())
            .unwrap_or_default();
        if offered.is_empty() && !dials(&name) {
            body.remove("reasoning");
            return Ok(());
        }
        let levels = if offered.is_empty() {
            known(&name)
        } else {
            offered
        };
        body.set("reasoning", obj! { "effort" => nearest(&levels, effort) });
        Ok(())
    }

    fn web_search(&self, _model: &str) -> Option<Value> {
        Some(obj! { "type" => "web_search" })
    }
}

fn window_of(item: &Value) -> Option<u64> {
    let largest = item
        .list("context_windows")
        .iter()
        .filter_map(Value::as_f64)
        .fold(None, |most: Option<f64>, each| {
            Some(most.map_or(each, |most| most.max(each)))
        });
    let found = largest
        .map(Value::Number)
        .or_else(|| {
            [item.at("context_window"), item.at("context_length")]
                .into_iter()
                .find(|value| !matches!(value, Value::Null))
                .cloned()
        })
        .unwrap_or(Value::Null);
    crate::wires::catalog::positive(&found)
}

fn model_of(item: &Value) -> Option<Model> {
    let id = item.text("id");
    let lower = id.to_lowercase();
    if !lower.starts_with("grok") || SKIPPED.iter().any(|part| lower.contains(part)) {
        return None;
    }
    let mut found = Model::new(ID, id, &format!("{id} (Grok)"));
    found.window = window_of(item);
    let reasons = match item.at("supports_reasoning_effort") {
        Value::Bool(flag) => *flag,
        _ => dials(id),
    };
    found.capabilities = Some(Capabilities {
        reasoning: reasons,
        reasoning_levels: if dials(id) { known(id) } else { Vec::new() },
        ..Capabilities::default()
    });
    Some(found)
}

fn first<'a>(values: &[&'a Value]) -> &'a Value {
    values
        .iter()
        .find(|value| !matches!(value, Value::Null))
        .copied()
        .unwrap_or(&Value::Null)
}

fn used_of(value: &Value) -> Option<f64> {
    let config = match value.at("config") {
        Value::Null => value,
        found => found,
    };
    number(first(&[
        config.at("creditUsagePercent"),
        config.at("credit_usage_percent"),
    ]))
}

fn reset_of(value: &Value) -> Option<String> {
    let config = value.at("config");
    let period = first(&[
        config.at("currentPeriod"),
        value.at("currentPeriod"),
        config.at("current_period"),
    ]);
    instant(first(&[
        period.at("end"),
        period.at("endsAt"),
        period.at("end_at"),
    ]))
}

struct DeviceCode {
    device_code: String,
    user_code: String,
    open: String,
    interval: u64,
    expires_in: u64,
}

fn device(status: u16, body: &str) -> Result<DeviceCode, String> {
    let failed = || format!("xAI refused the device sign-in (HTTP {status}); try again");
    if status != 200 {
        return Err(failed());
    }
    let value = parse(body).ok_or_else(failed)?;
    let open = text_field(&value, "verification_uri_complete")
        .or_else(|| text_field(&value, "verification_uri"))
        .ok_or_else(failed)?;
    if !open.starts_with("https://") {
        return Err(failed());
    }
    Ok(DeviceCode {
        device_code: text_field(&value, "device_code").ok_or_else(failed)?,
        user_code: text_field(&value, "user_code").ok_or_else(failed)?,
        open,
        interval: integer(&value, "interval").unwrap_or(5).max(1),
        expires_in: integer(&value, "expires_in").unwrap_or(900).max(60),
    })
}

enum Poll {
    Granted,
    Pending,
    Slow,
}

fn polled(status: u16, body: &str) -> Result<Poll, String> {
    let value = parse(body).unwrap_or(Value::Null);
    if status == 200 && text_field(&value, "access_token").is_some() {
        return Ok(Poll::Granted);
    }
    match value.at("error").as_str() {
        Some("authorization_pending") => Ok(Poll::Pending),
        Some("slow_down") => Ok(Poll::Slow),
        Some(error) => Err(text_field(&value, "error_description").unwrap_or(error.to_string())),
        None => Err(format!("xAI sign-in failed (HTTP {status}); try again")),
    }
}

fn wait(ctx: &Ctx, code: &DeviceCode) -> Result<(u16, String), String> {
    let step = Form {
        url: ctx.settings.get("token_url").to_string(),
        content_type: "application/x-www-form-urlencoded",
        body: form(&[
            ("grant_type", GRANT),
            ("client_id", ctx.settings.get("client_id")),
            ("device_code", &code.device_code),
        ]),
    };
    let (mut pause, mut waited) = (code.interval, 0);
    loop {
        if waited >= code.expires_in {
            return Err("the xAI code expired before it was approved; sign in again".to_string());
        }
        ctx.clock.sleep(pause);
        waited += pause;
        let Ok(reached) = post(ctx, &step) else {
            continue;
        };
        match polled(reached.status, &reached.body)? {
            Poll::Granted => return Ok((reached.status, reached.body)),
            Poll::Pending => {}
            Poll::Slow => pause = (pause + 5).min(MAX_INTERVAL),
        }
    }
}

impl Provider for Grok {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Grok Subscription",
            label: "Grok",
            access: Access::Code,
            rank: 60,
            window: 500_000,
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

    fn headers(&self, _ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        let mut sent = vec![pair("accept", "text/event-stream")];
        if config.keyed() {
            sent.push(bearer(config.api_key.trim()));
        } else if config.auth.is_some() {
            sent.push(bearer(config.access_token()));
        }
        sent
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(&GrokHooks { ctx }, input, ctx.random)?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(responses::classify, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Option<Call> {
        let headers = self.headers(ctx, config);
        Some(get(config, ctx.settings.get("api"), headers, "/models"))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        let models = items(value, "data")?.iter().filter_map(model_of).collect();
        Ok(Page { models, next: None })
    }

    fn finish(&self, _ctx: &Ctx, _config: &Config, mut models: Vec<Model>) -> Vec<Model> {
        models.sort_by(|a, b| b.id.cmp(&a.id));
        models
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        let start = Form {
            url: ctx.settings.get("device_code_url").to_string(),
            content_type: "application/x-www-form-urlencoded",
            body: form(&[
                ("client_id", ctx.settings.get("client_id")),
                ("scope", ctx.settings.get("scopes")),
            ]),
        };
        let reached = post(ctx, &start)?;
        let code = device(reached.status, &reached.body)?;
        ctx.browser.open(&code.open, Some(&code.user_code))?;
        let (status, body) = wait(ctx, &code)?;
        let auth = self.tokens(
            ctx,
            &TokenAnswer {
                status,
                body: &body,
                previous: None,
                now_ms: ctx.clock.now_ms(),
            },
        )?;
        Ok(Config {
            auth: Some(auth),
            ..Config::default()
        })
    }

    fn routing(&self) -> Routing {
        Routing {
            owns: vec!["grok"],
            serves_all: false,
            aliases: Vec::new(),
            tier_models: vec![
                ("main", "grok-4.7"),
                ("plan", "grok-4.7"),
                ("explore", "grok-4.20-0309-non-reasoning"),
                ("small", "grok-4.20-0309-non-reasoning"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: xai(),
            prefixes: Vec::new(),
            date: XAI_PRICE_DATE,
            later_discount: None,
            search_price: Some(XAI_SEARCH_PRICE),
        }
    }

    fn session(&self) -> Option<&dyn Session> {
        Some(self)
    }

    fn plan_limits(&self) -> Option<&dyn PlanLimits> {
        Some(self)
    }
}

impl Session for Grok {
    fn retries_after_refresh(&self, status: u16) -> bool {
        status == 401
    }

    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        if previous.refresh_token.is_empty() {
            return None;
        }
        Some(form_request(
            ctx.settings.get("token_url"),
            &[
                ("grant_type", "refresh_token"),
                ("client_id", ctx.settings.get("client_id")),
                ("refresh_token", &previous.refresh_token),
            ],
        ))
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        oauth::standard(&Reply {
            status: answer.status,
            body: answer.body,
            previous: answer.previous,
            email: None,
            now_ms: answer.now_ms,
        })
    }
}

impl PlanLimits for Grok {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        if config.keyed() {
            return None;
        }
        let mut headers: Vec<(String, String)> = self
            .headers(ctx, config)
            .into_iter()
            .filter(|(name, _)| name != "accept")
            .collect();
        headers.push(pair("accept", "application/json"));
        Some(Call {
            url: ctx.settings.get("usage_url").to_string(),
            headers,
            body: None,
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        expect_object(value, "Grok billing")?;
        let label = pick(language, "Credits", "Créditos", "Créditos");
        let found = used_of(value)
            .map(|used| window("credits", label, used, reset_of(value)))
            .into_iter()
            .collect();
        let tier = first(&[
            value.at("subscription_tier"),
            value.at("subscriptionTier"),
            value.at("config").at("subscription_tier"),
        ]);
        Ok(Plan {
            plan: titled(tier),
            windows: found,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Grok, ID};
    use crate::jv::Jv;
    use crate::support::host::{Env, FakeHost, encode, header, keyed, model_of, turn_of};
    use json::Value;
    use sdk::{Capabilities, Config, PlanLimits, Provider, Session, TokenAnswer, Tokens, Turn};

    const CLIENT: &str = "b1a00492-073a-47ea-816f-4c329264a828";
    const CODE: &str = "https://auth.x.ai/oauth2/device/code";
    const TOKEN: &str = "https://auth.x.ai/oauth2/token";

    fn signed_in() -> Config {
        Config {
            auth: Some(Tokens {
                access_token: "a".to_string(),
                refresh_token: "r".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        }
    }

    fn code(interval: u32, expires_in: u32) -> String {
        format!(
            r#"{{"device_code":"dc","user_code":"AB-12","verification_uri":"https://accounts.x.ai/device","verification_uri_complete":"https://accounts.x.ai/device?code=AB-12","interval":{interval},"expires_in":{expires_in}}}"#
        )
    }

    const GRANTED: &str = r#"{"access_token":"at","refresh_token":"rt","expires_in":21600}"#;

    fn pending() -> (u16, &'static str) {
        (400, r#"{"error":"authorization_pending"}"#)
    }

    fn slow() -> (u16, &'static str) {
        (400, r#"{"error":"slow_down"}"#)
    }

    fn signed(replies: &[(u16, &str)]) -> (Result<Config, String>, Env) {
        let host = replies
            .iter()
            .fold(FakeHost::default(), |host, (status, body)| {
                host.reply(*status, body)
            });
        let env = Env::new(Grok.settings(), host);
        (Grok.sign_in(&env.ctx()), env)
    }

    fn sent(model: &str, effort: &str, chosen: Option<&sdk::Model>) -> Value {
        encode(
            &Grok,
            &Env::new(Grok.settings(), FakeHost::default()),
            &turn_of(model, effort),
            chosen,
            &signed_in(),
        )
        .map(|request| request.body)
        .unwrap_or_else(|e| panic!("{e}"))
    }

    fn page(text: &str) -> Vec<sdk::Model> {
        let env = Env::new(Grok.settings(), FakeHost::default());
        let value = json::parse(text).unwrap_or(Value::Null);
        let models = Grok
            .page(&env.ctx(), &signed_in(), &value)
            .map(|page| page.models)
            .unwrap_or_default();
        Grok.finish(&env.ctx(), &signed_in(), models)
    }

    fn levels(model: &sdk::Model) -> Vec<String> {
        model
            .capabilities
            .as_ref()
            .map(|caps| caps.reasoning_levels.clone())
            .unwrap_or_default()
    }

    #[test]
    fn the_subscription_needs_both_tokens_and_a_key_is_enough() {
        let only_access = Config {
            auth: Some(Tokens {
                access_token: "a".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert!(Grok.check(&signed_in()).is_ok());
        assert!(Grok.check(&only_access).is_err());
        assert!(Grok.check(&keyed("xai-1")).is_ok());
    }

    #[test]
    fn turns_go_to_the_xai_responses_api_with_the_bearer() {
        let env = Env::new(Grok.settings(), FakeHost::default());
        let request = encode(&Grok, &env, &turn_of("model-1", "high"), None, &signed_in())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(request.url, "https://api.x.ai/v1/responses");
        assert_eq!(header(&request.headers, "authorization"), Some("Bearer a"));
        assert_eq!(request.body.text("model"), "model-1");
        assert_eq!(request.body.at("reasoning"), &Value::Null);
        assert_eq!(request.body.at("store"), &Value::Bool(false));
        assert!(Grok.retries_after_refresh(401));
        assert!(!Grok.retries_after_refresh(403));
    }

    #[test]
    fn a_refresh_is_a_form_to_the_xai_token_endpoint_and_a_rotated_token_replaces_the_old() {
        let env = Env::new(Grok.settings(), FakeHost::default());
        let previous = Tokens {
            access_token: "old".to_string(),
            refresh_token: "r0".to_string(),
            ..Tokens::default()
        };
        let form = Grok
            .refresh(&env.ctx(), &previous)
            .unwrap_or_else(|| panic!("no form"));
        assert_eq!(form.url, TOKEN);
        assert_eq!(form.content_type, "application/x-www-form-urlencoded");
        assert!(form.body.contains("grant_type=refresh_token"));
        assert!(form.body.contains("refresh_token=r0"));
        assert!(form.body.contains(&format!("client_id={CLIENT}")));
        let fresh = Grok
            .tokens(
                &env.ctx(),
                &TokenAnswer {
                    status: 200,
                    body: r#"{"access_token":"new","refresh_token":"r1","expires_in":21600}"#,
                    previous: Some(&previous),
                    now_ms: 0,
                },
            )
            .unwrap_or_default();
        assert_eq!(
            (fresh.access_token.as_str(), fresh.refresh_token.as_str()),
            ("new", "r1")
        );
        let refused = Grok.tokens(
            &env.ctx(),
            &TokenAnswer {
                status: 400,
                body: "{}",
                previous: Some(&previous),
                now_ms: 0,
            },
        );
        assert!(refused.is_err());
        assert!(Grok.refresh(&env.ctx(), &Tokens::default()).is_none());
    }

    #[test]
    fn the_catalog_keeps_grok_chat_models_with_their_largest_window_newest_id_first() {
        let models = page(
            r#"{"data":[{"id":"grok-4.6","context_windows":[256000,500000]},{"id":"grok-4.20-0309-non-reasoning","context_window":2000000},{"id":"grok-imagine-image"},{"id":"grok-composer-2.5-fast","supports_reasoning_effort":false},{"id":"other-model"}]}"#,
        );
        let ids: Vec<&str> = models.iter().map(|model| model.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "grok-subscription:grok-composer-2.5-fast",
                "grok-subscription:grok-4.6",
                "grok-subscription:grok-4.20-0309-non-reasoning"
            ]
        );
        let reasoning: Vec<bool> = models
            .iter()
            .map(|model| model.capabilities.as_ref().is_some_and(|c| c.reasoning))
            .collect();
        assert_eq!(reasoning, vec![false, true, false]);
        assert_eq!(
            (models[1].window, models[2].window),
            (Some(500_000), Some(2_000_000))
        );
        let env = Env::new(Grok.settings(), FakeHost::default());
        let call = Grok
            .catalog(&env.ctx(), &signed_in(), "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://api.x.ai/v1/models");
        assert!(Grok.page(&env.ctx(), &signed_in(), &Value::Null).is_err());
    }

    #[test]
    fn the_provider_declares_the_levels_each_family_offers() {
        let models = page(
            r#"{"data":[{"id":"grok-4.6"},{"id":"grok-4.5","supports_reasoning_effort":false},{"id":"grok-code","supports_reasoning_effort":true},{"id":"grok-2"}]}"#,
        );
        let find = |id: &str| {
            models
                .iter()
                .find(|model| model.bare_id() == id)
                .cloned()
                .unwrap_or_else(|| panic!("{id} missing"))
        };
        assert_eq!(
            levels(&find("grok-4.6")),
            ["low", "medium", "high", "xhigh"]
        );
        assert_eq!(levels(&find("grok-4.5")), ["low", "medium", "high"]);
        let code = find("grok-code");
        assert!(
            code.capabilities
                .is_some_and(|c| c.reasoning && c.reasoning_levels.is_empty())
        );
        assert!(levels(&find("grok-2")).is_empty());
    }

    #[test]
    fn the_body_carries_the_bare_model_and_xais_effort_alone() {
        assert_eq!(
            sent("grok-4.6", "high", None).at("reasoning").to_json(),
            r#"{"effort":"high"}"#
        );
        assert_eq!(
            sent("grok-4.3", "medium", None).at("reasoning").to_json(),
            r#"{"effort":"medium"}"#
        );
        for plain in ["grok-4.20-0309-non-reasoning", "grok-composer-2.5-fast"] {
            assert_eq!(sent(plain, "high", None).at("reasoning"), &Value::Null);
        }
    }

    #[test]
    fn the_highest_efforts_fall_to_what_the_family_accepts() {
        let effort = |model: &str, asked: &str| {
            sent(model, asked, None)
                .at("reasoning")
                .text("effort")
                .to_string()
        };
        assert_eq!(effort("grok-4.6", "max"), "xhigh");
        assert_eq!(effort("grok-4.6-fast", "xhigh"), "xhigh");
        assert_eq!(effort("grok-4.5", "xhigh"), "high");
        assert_eq!(effort("grok-4.3", "low"), "low");
    }

    #[test]
    fn the_catalogs_levels_win_over_the_known_families() {
        let model = model_of(
            ID,
            "grok-9",
            Capabilities {
                reasoning: true,
                reasoning_levels: vec!["medium".to_string(), "high".to_string()],
                ..Capabilities::default()
            },
        );
        assert_eq!(
            sent("grok-9", "low", Some(&model))
                .at("reasoning")
                .to_json(),
            r#"{"effort":"medium"}"#
        );
    }

    #[test]
    fn the_device_flow_waits_for_approval_and_keeps_both_tokens() {
        let start = code(5, 600);
        let (config, env) = signed(&[(200, &start), pending(), slow(), (200, GRANTED)]);
        let auth = config
            .unwrap_or_else(|e| panic!("{e}"))
            .auth
            .unwrap_or_default();
        assert_eq!(
            (auth.access_token.as_str(), auth.refresh_token.as_str()),
            ("at", "rt")
        );
        assert_eq!(
            *env.host.opened.borrow(),
            vec![(
                "https://accounts.x.ai/device?code=AB-12".to_string(),
                Some("AB-12".to_string())
            )]
        );
        assert_eq!(*env.host.waits.borrow(), vec![5, 5, 10]);
        let urls: Vec<String> = env
            .host
            .sent
            .borrow()
            .iter()
            .map(|s| s.url.clone())
            .collect();
        assert_eq!(urls, vec![CODE, TOKEN, TOKEN, TOKEN]);
    }

    #[test]
    fn the_code_is_asked_for_with_the_grok_scopes_and_polled_with_the_device_grant() {
        let start = code(5, 600);
        let (config, env) = signed(&[(200, &start), (200, GRANTED)]);
        assert!(config.is_ok());
        let sent = env.host.sent.borrow();
        assert!(
            sent[0]
                .body
                .starts_with(&format!("client_id={CLIENT}&scope="))
        );
        assert!(sent[0].body.contains("api%3Aaccess"));
        assert!(
            sent[1]
                .body
                .starts_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code")
        );
    }

    #[test]
    fn the_slow_down_pause_is_capped_and_a_bad_start_never_opens_a_browser() {
        let start = code(58, 600);
        let (config, env) = signed(&[(200, &start), slow(), (200, GRANTED)]);
        assert!(config.is_ok());
        assert_eq!(*env.host.waits.borrow(), vec![58, 60]);
        let (refused, _) = signed(&[(400, &code(5, 600))]);
        assert!(refused.is_err());
        let insecure = r#"{"device_code":"d","user_code":"u","verification_uri":"http://x"}"#;
        let (error, env) = signed(&[(200, insecure)]);
        assert!(error.is_err());
        assert!(env.host.opened.borrow().is_empty());
    }

    #[test]
    fn a_refused_or_expired_code_ends_the_sign_in() {
        let start = code(5, 600);
        let (denied, _) = signed(&[
            (200, &start),
            (
                400,
                r#"{"error":"access_denied","error_description":"denied"}"#,
            ),
        ]);
        assert_eq!(denied.err().as_deref(), Some("denied"));
        let short = code(5, 60);
        let mut replies = vec![(200, short.as_str())];
        replies.extend((0..12).map(|_| pending()));
        let (expired, _) = signed(&replies);
        assert!(expired.err().is_some_and(|error| error.contains("expired")));
    }

    #[test]
    fn the_credit_share_used_and_the_plan_are_read_from_the_billing_answer() {
        let env = Env::new(Grok.settings(), FakeHost::default());
        let value = json::parse(
            r#"{"config":{"creditUsagePercent":37.5,"currentPeriod":{"end":"2026-12-01T00:00:00Z"}},"subscription_tier":"SuperGrok"}"#,
        )
        .unwrap_or(Value::Null);
        let usage = Grok
            .windows(&env.ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan.as_deref(), Some("SuperGrok"));
        assert_eq!(usage.windows.len(), 1);
        let credits = &usage.windows[0];
        assert_eq!(credits.label, "Créditos");
        assert_eq!(credits.used_percent, 37.5);
        assert_eq!(credits.resets_at.as_deref(), Some("2026-12-01T00:00:00Z"));
        assert!(Grok.windows(&env.ctx(), &Value::Null, "en").is_err());
        let bare = json::parse(r#"{"credit_usage_percent":5}"#).unwrap_or(Value::Null);
        let usage = Grok.windows(&env.ctx(), &bare, "en").unwrap_or_default();
        assert_eq!(usage.windows[0].label, "Credits");
    }

    #[test]
    fn the_billing_call_is_a_json_get_and_an_api_key_has_no_plan_credits() {
        let env = Env::new(Grok.settings(), FakeHost::default());
        let call = Grok
            .limits(&env.ctx(), &signed_in())
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(
            call.url,
            "https://cli-chat-proxy.grok.com/v1/billing?format=credits"
        );
        assert_eq!(header(&call.headers, "authorization"), Some("Bearer a"));
        assert_eq!(header(&call.headers, "accept"), Some("application/json"));
        assert_eq!(
            call.headers.iter().filter(|(n, _)| n == "accept").count(),
            1
        );
        let config = keyed(" xai-1 ");
        assert_eq!(
            header(&Grok.headers(&env.ctx(), &config), "authorization"),
            Some("Bearer xai-1")
        );
        assert!(Grok.limits(&env.ctx(), &config).is_none());
    }

    #[test]
    fn a_turn_with_a_conversation_key_names_its_cache() {
        let turn = Turn {
            ..turn_of("grok-4.6", "high")
        };
        let env = Env::new(Grok.settings(), FakeHost::default());
        let body = encode(&Grok, &env, &turn, None, &signed_in())
            .map(|request| request.body)
            .unwrap_or(Value::Null);
        assert_eq!(body.text("prompt_cache_key"), "conversation-1");
    }
}
