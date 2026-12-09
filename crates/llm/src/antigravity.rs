use crate::jv::{Jv, Jx, parse};
use crate::obj;
use crate::prices::vertex::{VERTEX_PRICE_DATE, vertex, vertex_partners};
use crate::prices::{merge, with_suffixes};
use crate::support::flow::{self, Browser};
use crate::support::limits::{instant, number, window};
use crate::support::oauth::{self, Reply, component, form, form_request};
use crate::support::{bearer, items, pair, refreshable, root};
use crate::wires::catalog::positive;
use crate::wires::cloud_code::{self, is_server_tool};
use crate::wires::common::WEB_SEARCH;
use crate::wires::{Hooks, Wire, classify_with, encode_with, expect_object, frame_with};
use json::Value;
use sdk::{
    Access, Call, Capabilities, Config, Ctx, EncodeInput, Event, Form, Frame, Framing, Info, Model,
    Page, Plan, PlanLimits, Pricing, Provider, Refusal, Refused, Request, Routing, Session,
    Setting, State, TokenAnswer, Tokens, Turn,
};

pub const ID: &str = "antigravity-subscription";
const FREE_TIER: &str = "free-tier";
const TIERS: [&str; 4] = ["minimal", "low", "medium", "high"];
const ONBOARD_ATTEMPTS: u32 = 10;
const ONBOARD_WAIT: u64 = 5;
const CLAUDE_ROOM: u64 = 8192;
const PATH: &str = "/v1internal:streamGenerateContent?alt=sse";
const NOT_TEXT: [&str; 5] = ["image", "tts", "audio", "embedding", "live"];

const fn setting(key: &'static str, default: &'static str, description: &'static str) -> Setting {
    Setting {
        key,
        default,
        description,
    }
}

const SETTINGS: [Setting; 14] = [
    setting(
        "client_id",
        "1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com",
        "The OAuth client id",
    ),
    setting(
        "client_secret",
        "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",
        "The OAuth client secret of the installed app; it ships with the app and identifies it, not you",
    ),
    setting(
        "authorize_url",
        "https://accounts.google.com/o/oauth2/v2/auth",
        "Where the browser sign-in starts",
    ),
    setting(
        "token_url",
        "https://oauth2.googleapis.com/token",
        "Where tokens are issued and renewed",
    ),
    setting(
        "userinfo_url",
        "https://www.googleapis.com/oauth2/v1/userinfo?alt=json",
        "Where the signed-in account is read",
    ),
    setting(
        "api",
        "https://daily-cloudcode-pa.googleapis.com",
        "The model API",
    ),
    setting(
        "gemini_api",
        "https://generativelanguage.googleapis.com/v1beta",
        "The Gemini API used with an API key",
    ),
    setting(
        "web_search",
        "app",
        "With a Gemini API key, what answers a web search: app (the search of the app) or google (Grounding with Google Search, billed by Google under its own terms)",
    ),
    setting(
        "scopes",
        "https://www.googleapis.com/auth/cloud-platform https://www.googleapis.com/auth/userinfo.email https://www.googleapis.com/auth/userinfo.profile https://www.googleapis.com/auth/cclog https://www.googleapis.com/auth/experimentsandconfigs",
        "The OAuth scopes, separated by spaces",
    ),
    setting(
        "callback_port",
        "51121",
        "The port the sign-in listens on (0 picks a free one)",
    ),
    setting(
        "callback_path",
        "/oauth-callback",
        "The path the sign-in returns to",
    ),
    setting("version", "2.24.0", "The client version sent"),
    setting(
        "default_project",
        "rising-fact-p41fc",
        "The project used when the account names none",
    ),
    setting(
        "fallback_models",
        "gemini-4-argon-high gemini-3.8-flash-high gemini-3.8-flash-medium gemini-3.8-flash-low claude-opus-5-5-high claude-sonnet-5-5-high gpt-oss-120b-medium",
        "The models offered when the catalog cannot be read, separated by spaces",
    ),
];

pub struct Antigravity;

fn user_agent(ctx: &Ctx) -> String {
    let os = if ctx.platform.os == "macos" {
        "darwin"
    } else {
        ctx.platform.os.as_str()
    };
    let arch = match ctx.platform.arch.as_str() {
        "aarch64" => "arm64",
        "x86_64" => "amd64",
        other => other,
    };
    format!(
        "antigravity/hub/{} (aidev_client; os_type={os}; arch={arch})",
        ctx.settings.get("version")
    )
}

fn signed(ctx: &Ctx, token: &str) -> Vec<(String, String)> {
    vec![
        bearer(token),
        pair("content-type", "application/json"),
        pair("accept", "text/event-stream"),
        pair("user-agent", &user_agent(ctx)),
    ]
}

fn key_headers(config: &Config) -> Vec<(String, String)> {
    vec![
        pair("x-goog-api-key", &config.api_key),
        pair("content-type", "application/json"),
        pair("accept", "text/event-stream"),
    ]
}

fn model_name(body: &Value) -> String {
    let name = body.text("model");
    name.rsplit(':').next().unwrap_or(name).to_string()
}

fn family(name: &str) -> &'static str {
    if name.contains("claude") {
        "claude"
    } else if name.starts_with("gemini-2") {
        "budget"
    } else if name.starts_with("gemini-") {
        "levels"
    } else {
        "other"
    }
}

fn suffix_of(name: &str) -> Option<&'static str> {
    TIERS
        .iter()
        .find(|tier| name.ends_with(&format!("-{tier}")))
        .copied()
}

fn budget(name: &str, level: &str) -> u64 {
    let (low, medium, high) = if name.starts_with("gemini-2.5-flash") {
        (6144, 12_288, 24_576)
    } else if name.contains("claude") || name.starts_with("gemini-2.5-pro") {
        (8192, 16_384, 32_768)
    } else {
        (4096, 8192, 16_384)
    };
    match level {
        "minimal" | "low" => low,
        "medium" => medium,
        _ => high,
    }
}

fn thinking(name: &str, level: &str, most: &mut u64) -> Option<Value> {
    let tiered = suffix_of(name).is_some();
    match family(name) {
        "claude" => {
            if !name.contains("thinking") && !tiered {
                return None;
            }
            let room = budget(name, level);
            if *most <= room {
                *most = room + CLAUDE_ROOM;
            }
            Some(obj! { "include_thoughts" => true, "thinking_budget" => room })
        }
        "levels" if tiered => Some(obj! { "includeThoughts" => true }),
        "levels" => Some(obj! {
            "includeThoughts" => true,
            "thinkingLevel" => if level == "high" { "high" } else { "low" },
        }),
        "budget" => {
            Some(obj! { "includeThoughts" => true, "thinkingBudget" => budget(name, level) })
        }
        _ => None,
    }
}

fn shape(body: &mut Value, effort: &str) {
    let mut inner = body.at("request").clone();
    if !inner.is_object() {
        inner = Value::Object(Vec::new());
    }
    let name = model_name(body);
    let mut most = inner
        .at("generationConfig")
        .number("maxOutputTokens")
        .filter(|n| *n >= 0.0)
        .map_or(0, |n| n as u64);
    let thought = thinking(&name, suffix_of(&name).unwrap_or(effort), &mut most);
    let mut generation = obj! { "maxOutputTokens" => most };
    if let Some(thought) = thought {
        generation.set("thinkingConfig", thought);
    }
    inner.set("generationConfig", generation);
    if family(&name) == "claude" && inner.at("tools") != &Value::Null {
        inner.set(
            "toolConfig",
            obj! { "functionCallingConfig" => obj! { "mode" => "VALIDATED" } },
        );
    }
    body.set("request", inner);
    body.set("userAgent", "antigravity".jx());
    body.set("requestType", "agent".jx());
    let id = format!("agent-{}", body.text("requestId"));
    body.set("requestId", id.jx());
}

fn without_server_tools(inner: &mut Value) {
    let kept: Vec<Value> = inner
        .list("contents")
        .iter()
        .map(|content| {
            let parts: Vec<Value> = content
                .list("parts")
                .iter()
                .filter(|part| !is_server_tool(part))
                .cloned()
                .collect();
            let mut next = content.clone();
            next.set("parts", Value::Array(parts));
            next
        })
        .filter(|content| !content.list("parts").is_empty())
        .collect();
    inner.set("contents", Value::Array(kept));
}

fn grounded(name: &str, inner: &mut Value, allowed: bool) {
    let combines = family(name) == "levels";
    let declared: Vec<Value> = inner
        .at("tools")
        .as_list()
        .first()
        .map(|first| first.list("functionDeclarations").to_vec())
        .unwrap_or_default();
    let others: Vec<Value> = declared
        .iter()
        .filter(|tool| tool.text("name") != WEB_SEARCH)
        .cloned()
        .collect();
    let searches = allowed
        && others.len() < declared.len()
        && (combines || (family(name) == "budget" && others.is_empty()));
    if searches {
        let mut tools = vec![obj! { "googleSearch" => Value::Object(Vec::new()) }];
        if !others.is_empty() {
            tools.push(obj! { "functionDeclarations" => others });
        }
        inner.set("tools", Value::Array(tools));
    }
    if !combines || !allowed {
        without_server_tools(inner);
        return;
    }
    let circulates = inner
        .list("contents")
        .iter()
        .any(|content| content.list("parts").iter().any(is_server_tool));
    if searches || circulates {
        let mut config = match inner.at("toolConfig") {
            found if found.is_object() => found.clone(),
            _ => Value::Object(Vec::new()),
        };
        config.set("includeServerSideToolInvocations", true.jx());
        inner.set("toolConfig", config);
    }
}

struct AntigravityHooks<'a, 'b> {
    ctx: &'a Ctx<'b>,
}

impl Hooks for AntigravityHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::CloudCode
    }

    fn path(&self, config: &Config, _model: Option<&Model>, body: &Value) -> String {
        if config.keyed() {
            format!(
                "/models/{}:streamGenerateContent?alt=sse",
                component(&model_name(body))
            )
        } else {
            PATH.to_string()
        }
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Antigravity.headers(self.ctx, config)
    }

    fn shape(
        &self,
        _model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        _turn: &Turn,
    ) -> Result<(), String> {
        shape(body, effort);
        Ok(())
    }

    fn bind(&self, config: &Config, mut body: Value) -> Value {
        let mut inner = body.at("request").clone();
        if !config.keyed() {
            without_server_tools(&mut inner);
            body.set("request", inner);
            body.set("project", config.account().jx());
            return body;
        }
        inner.remove("sessionId");
        let allowed = self.ctx.settings.get("web_search") == "google";
        grounded(&model_name(&body), &mut inner, allowed);
        inner
    }
}

fn text_of(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn model_of(given: &str, item: &Value) -> Option<Model> {
    let mut id = given.trim();
    while let Some(rest) = id.strip_prefix("models/") {
        id = rest;
    }
    if id.is_empty() || id.starts_with("chat_") || id.starts_with("tab_") || id.contains("image") {
        return None;
    }
    let label = text_of(item.at("displayName")).unwrap_or_else(|| id.to_string());
    let mut found = Model::new(ID, id, &label);
    found.window = positive(item.at("maxTokens")).or_else(|| positive(item.at("inputTokenLimit")));
    found.capabilities = Some(Capabilities {
        reasoning: !id.starts_with("gpt-oss"),
        max_output_tokens: positive(item.at("maxOutputTokens"))
            .or_else(|| positive(item.at("outputTokenLimit"))),
        ..Capabilities::default()
    });
    Some(found)
}

fn generating(item: &Value) -> Option<Model> {
    let methods = item.list("supportedGenerationMethods");
    let name = item.text("name");
    let id = name.strip_prefix("models/").unwrap_or(name);
    let streams = methods
        .iter()
        .any(|method| method.as_str() == Some("streamGenerateContent"));
    if !id.starts_with("gemini-") || !streams || NOT_TEXT.iter().any(|part| id.contains(part)) {
        return None;
    }
    let label = text_of(item.at("displayName")).unwrap_or_else(|| id.to_string());
    let mut found = Model::new(ID, id, &label);
    found.window = positive(item.at("inputTokenLimit"));
    found.capabilities = Some(Capabilities {
        reasoning: item.at("thinking") == &Value::Bool(true),
        max_output_tokens: positive(item.at("outputTokenLimit")),
        ..Capabilities::default()
    });
    Some(found)
}

fn bucket(entry: &Value) -> Option<sdk::Window> {
    let quota = entry.at("quotaInfo");
    let remaining = number(quota.at("remainingFraction"))?;
    let id_text = entry.text("bucketId");
    let name = text_of(entry.at("displayName")).unwrap_or_else(|| id_text.to_string());
    let id = match id_text.trim() {
        "" => name.clone(),
        found => found.to_string(),
    };
    Some(window(
        &id,
        &name,
        (1.0 - remaining) * 100.0,
        instant(quota.at("resetTime")),
    ))
}

fn project_of(value: &Value) -> Option<String> {
    let project = value.at("cloudaicompanionProject");
    text_of(project).or_else(|| text_of(project.at("id")))
}

fn tier_of(value: &Value) -> String {
    let id = |tier: &Value| Some(tier.text("id").to_string()).filter(|id| !id.is_empty());
    let tiers = value.list("allowedTiers");
    tiers
        .iter()
        .find(|tier| tier.at("isDefault") == &Value::Bool(true))
        .and_then(id)
        .or_else(|| tiers.first().and_then(id))
        .or_else(|| id(value.at("currentTier")))
        .unwrap_or_else(|| FREE_TIER.to_string())
}

impl Antigravity {
    fn secret_pairs<'a>(&self, ctx: &'a Ctx) -> [(&'static str, &'a str); 2] {
        [
            ("client_id", ctx.settings.get("client_id")),
            ("client_secret", ctx.settings.get("client_secret")),
        ]
    }

    fn token_form(&self, ctx: &Ctx, rest: &[(&str, &str)]) -> Form {
        let mut pairs: Vec<(&str, &str)> = self.secret_pairs(ctx).to_vec();
        pairs.extend_from_slice(rest);
        form_request(ctx.settings.get("token_url"), &pairs)
    }

    fn authorize(&self, ctx: &Ctx, challenge: &str, state: &str, redirect: &str) -> String {
        let settings = ctx.settings;
        let query = form(&[
            ("client_id", settings.get("client_id")),
            ("response_type", "code"),
            ("redirect_uri", redirect),
            ("scope", settings.get("scopes")),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
            ("state", state),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ]);
        format!("{}?{query}", settings.get("authorize_url"))
    }

    fn assist(&self, ctx: &Ctx, token: &str, method: &str, body: &Value) -> Option<Value> {
        let headers = vec![
            bearer(token),
            pair("content-type", "application/json"),
            pair("user-agent", &user_agent(ctx)),
        ];
        let url = format!("{}/v1internal:{method}", ctx.settings.get("api"));
        let reached = ctx.http.post(&url, &headers, &body.to_json()).ok()?;
        if reached.status == 200 {
            parse(&reached.body)
        } else {
            None
        }
    }

    fn project(&self, ctx: &Ctx, token: &str) -> String {
        let probe = obj! { "metadata" => obj! { "ideType" => "ANTIGRAVITY" } };
        let loaded = self.assist(ctx, token, "loadCodeAssist", &probe);
        if let Some(found) = loaded.as_ref().and_then(project_of) {
            return found;
        }
        let tier = loaded
            .as_ref()
            .map_or_else(|| FREE_TIER.to_string(), tier_of);
        let body = obj! {
            "tier_id" => tier,
            "metadata" => obj! {
                "ide_type" => "ANTIGRAVITY",
                "ide_version" => ctx.settings.get("version"),
                "ide_name" => "antigravity",
            },
        };
        for attempt in 0..ONBOARD_ATTEMPTS {
            let Some(answer) = self.assist(ctx, token, "onboardUser", &body) else {
                break;
            };
            if answer.at("done") == &Value::Bool(true) {
                return project_of(answer.at("response"))
                    .unwrap_or_else(|| ctx.settings.get("default_project").to_string());
            }
            if attempt + 1 < ONBOARD_ATTEMPTS {
                ctx.clock.sleep(ONBOARD_WAIT);
            }
        }
        ctx.settings.get("default_project").to_string()
    }

    fn email(&self, ctx: &Ctx, token: &str) -> Option<String> {
        let reached = ctx
            .http
            .get(ctx.settings.get("userinfo_url"), &[bearer(token)])
            .ok()?;
        if reached.status != 200 {
            return None;
        }
        let email = text_of(parse(&reached.body)?.at("email"))?;
        (email.contains('@') && email.len() <= 254).then_some(email)
    }
}

impl Provider for Antigravity {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Antigravity Subscription",
            label: "Antigravity",
            access: Access::Browser,
            rank: 80,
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
        if refreshable(config)?.account_id.is_empty() {
            return Err("the Antigravity project is missing; sign in again".to_string());
        }
        Ok(())
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        let key = if config.keyed() { "gemini_api" } else { "api" };
        ctx.settings.get(key).to_string()
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        if config.keyed() {
            key_headers(config)
        } else {
            signed(ctx, config.access_token())
        }
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(&AntigravityHooks { ctx }, input, ctx.random)?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(cloud_code::classify, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Option<Call> {
        if config.keyed() {
            let query = if after.is_empty() {
                "pageSize=1000".to_string()
            } else {
                format!("pageSize=1000&pageToken={}", component(after))
            };
            let mut headers: Vec<(String, String)> = key_headers(config)
                .into_iter()
                .filter(|(name, _)| name != "accept")
                .collect();
            headers.push(pair("accept", "application/json"));
            return Some(Call {
                url: format!(
                    "{}/models?{query}",
                    root(config, ctx.settings.get("gemini_api"))
                ),
                headers,
                body: None,
            });
        }
        Some(Call {
            url: format!(
                "{}/v1internal:fetchAvailableModels",
                root(config, ctx.settings.get("api"))
            ),
            headers: signed(ctx, config.access_token()),
            body: Some(obj! { "project" => config.account() }.to_json()),
        })
    }

    fn page(&self, _ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String> {
        if config.keyed() {
            let listed = items(value, "models")
                .map_err(|_| "the Gemini model list has no models; check the key".to_string())?;
            let next = text_of(value.at("nextPageToken"));
            let models = listed.iter().filter_map(generating).collect();
            return Ok(Page { models, next });
        }
        let models = match value.at("models") {
            Value::Array(listed) => listed
                .iter()
                .filter_map(|item| {
                    let id = item
                        .at("id")
                        .as_str()
                        .or_else(|| item.at("name").as_str())?;
                    model_of(id, item)
                })
                .collect(),
            Value::Object(entries) => entries
                .iter()
                .filter_map(|(id, item)| model_of(id, item))
                .collect(),
            _ => Vec::new(),
        };
        Ok(Page { models, next: None })
    }

    fn finish(&self, ctx: &Ctx, config: &Config, models: Vec<Model>) -> Vec<Model> {
        if config.keyed() || !models.is_empty() {
            return models;
        }
        ctx.settings
            .words("fallback_models")
            .iter()
            .filter_map(|id| model_of(id, &Value::Null))
            .collect()
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        let authorize = |challenge: &str, state: &str, redirect: &str| {
            self.authorize(ctx, challenge, state, redirect)
        };
        let exchange = |code: &str, _state: &str, verifier: &str, redirect: &str| {
            self.token_form(
                ctx,
                &[
                    ("code", code),
                    ("grant_type", "authorization_code"),
                    ("redirect_uri", redirect),
                    ("code_verifier", verifier),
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
        let mut auth = flow::browser(ctx, &flow)?;
        auth.account_id = self.project(ctx, &auth.access_token);
        if auth.email.is_none() {
            auth.email = self.email(ctx, &auth.access_token);
        }
        Ok(Config {
            auth: Some(auth),
            ..Config::default()
        })
    }

    fn routing(&self) -> Routing {
        Routing {
            owns: Vec::new(),
            serves_all: true,
            aliases: Vec::new(),
            tier_models: vec![
                ("main", "gemini-4-argon-high"),
                ("plan", "gemini-4-argon-high"),
                ("explore", "gemini-3.8-flash-low"),
                ("small", "gemini-3.8-flash-low"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: with_suffixes(merge(vec![vertex(), vertex_partners()]), &TIERS),
            prefixes: Vec::new(),
            date: VERTEX_PRICE_DATE,
            later_discount: None,
            search_price: None,
        }
    }

    fn session(&self) -> Option<&dyn Session> {
        Some(self)
    }

    fn plan_limits(&self) -> Option<&dyn PlanLimits> {
        Some(self)
    }
}

impl Session for Antigravity {
    fn retries_after_refresh(&self, status: u16) -> bool {
        status == 401
    }

    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        if previous.refresh_token.is_empty() {
            return None;
        }
        Some(self.token_form(
            ctx,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &previous.refresh_token),
            ],
        ))
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        let mut fresh = oauth::standard(&Reply {
            status: answer.status,
            body: answer.body,
            previous: answer.previous,
            email: None,
            now_ms: answer.now_ms,
        })?;
        if fresh.refresh_token.is_empty() {
            return Err("Google returned no refresh token; sign in again".to_string());
        }
        fresh.account_id = answer
            .previous
            .map(|previous| previous.account_id.clone())
            .unwrap_or_default();
        Ok(fresh)
    }
}

impl PlanLimits for Antigravity {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        if config.keyed() {
            return None;
        }
        Some(Call {
            url: format!(
                "{}/v1internal:retrieveUserQuotaSummary",
                root(config, ctx.settings.get("api"))
            ),
            headers: vec![
                bearer(config.access_token()),
                pair("content-type", "application/json"),
                pair("accept", "application/json"),
                pair("user-agent", &user_agent(ctx)),
            ],
            body: Some(obj! { "project" => config.account() }.to_json()),
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, _language: &str) -> Result<Plan, String> {
        expect_object(value, "Antigravity quota")?;
        let found = value
            .list("groups")
            .iter()
            .flat_map(|group| group.list("buckets"))
            .filter_map(bucket)
            .collect();
        Ok(Plan {
            plan: None,
            windows: found,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Antigravity, ID};
    use crate::jv::Jv;
    use crate::support::host::{Env, FakeHost, encode, header, keyed, model_of, turn_of};
    use crate::support::oauth::challenge;
    use json::Value;
    use sdk::{Config, PlanLimits, Provider, Session, TokenAnswer, Tokens, Turn};

    const CLIENT: &str =
        "1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com";
    const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
    const TOKEN: &str = "https://oauth2.googleapis.com/token";
    const USERINFO: &str = "https://www.googleapis.com/oauth2/v1/userinfo?alt=json";
    const LOAD: &str = "https://daily-cloudcode-pa.googleapis.com/v1internal:loadCodeAssist";
    const ONBOARD: &str = "https://daily-cloudcode-pa.googleapis.com/v1internal:onboardUser";
    const TOKENS: &str = r#"{"access_token":"a","refresh_token":"r","expires_in":3599}"#;
    const SECRET: &str = "test-secret";

    fn env_with(host: FakeHost) -> Env {
        let mut env = Env::new(Antigravity.settings(), host);
        env.settings = std::mem::take(&mut env.settings).with("client_secret", SECRET);
        env
    }

    fn env() -> Env {
        env_with(FakeHost::default())
    }

    fn signed_in() -> Config {
        Config {
            auth: Some(Tokens {
                access_token: "a".to_string(),
                refresh_token: "r".to_string(),
                account_id: "proj-1".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        }
    }

    fn signed(replies: &[(u16, &str)]) -> (Result<Config, String>, Env) {
        let host = replies
            .iter()
            .fold(FakeHost::default(), |host, (status, body)| {
                host.reply(*status, body)
            })
            .visit("/oauth-callback", "code=c&state=r2x32&scope=x");
        let env = env_with(host);
        (Antigravity.sign_in(&env.ctx()), env)
    }

    fn account(replies: &[(u16, &str)]) -> Option<String> {
        signed(replies)
            .0
            .ok()
            .and_then(|config| config.auth)
            .map(|auth| auth.account_id)
    }

    fn sent_urls(env: &Env) -> Vec<String> {
        env.host
            .sent
            .borrow()
            .iter()
            .map(|s| s.url.clone())
            .collect()
    }

    fn read() -> sdk::ToolSpec {
        sdk::ToolSpec {
            name: "Read".to_string(),
            description: "Reads".to_string(),
            schema: json::parse(
                r#"{"type":"object","properties":{"file_path":{"type":"string"}}}"#,
            )
            .unwrap_or(Value::Null),
        }
    }

    fn canon(value: &Value) -> Value {
        match value {
            Value::Object(fields) => {
                let mut sorted: Vec<(String, Value)> = fields
                    .iter()
                    .map(|(key, each)| (key.clone(), canon(each)))
                    .collect();
                sorted.sort_by(|a, b| a.0.cmp(&b.0));
                Value::Object(sorted)
            }
            Value::Array(items) => Value::Array(items.iter().map(canon).collect()),
            other => other.clone(),
        }
    }

    fn turn(model: &str, effort: &str, tools: bool, most: u64) -> Turn {
        Turn {
            tools: if tools { vec![read()] } else { Vec::new() },
            max_tokens: most,
            conversation: "SESSION".to_string(),
            ..turn_of(model, effort)
        }
    }

    fn account_config() -> Config {
        let mut config = signed_in();
        if let Some(auth) = config.auth.as_mut() {
            auth.account_id = "account-1".to_string();
        }
        config
    }

    fn sent_at_most(model: &str, effort: &str, tools: bool, most: u64) -> Value {
        let mut body = encode(
            &Antigravity,
            &env(),
            &turn(model, effort, tools, most),
            None,
            &account_config(),
        )
        .map(|request| request.body)
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            body.text("requestId"),
            "agent-00000000-0000-4000-8000-0000000000aa"
        );
        body.set("requestId", Value::String("agent-ID".to_string()));
        body
    }

    fn page(config: &Config, value: &str) -> Vec<sdk::Model> {
        let parsed = json::parse(value).unwrap_or(Value::Null);
        Antigravity
            .page(&env().ctx(), config, &parsed)
            .map(|page| page.models)
            .unwrap_or_default()
    }

    fn onboarded_with(loaded: &str) -> Env {
        let done = r#"{"done":true,"response":{"cloudaicompanionProject":{"id":"p"}}}"#;
        let (config, env) = signed(&[(200, TOKENS), (200, loaded), (200, done)]);
        assert_eq!(config.map(|c| c.account().to_string()), Ok("p".to_string()));
        env
    }

    fn tier(env: &Env) -> String {
        let sent = env.host.sent.borrow();
        assert_eq!(sent[2].url, ONBOARD);
        json::parse(&sent[2].body)
            .map(|body| body.text("tier_id").to_string())
            .unwrap_or_default()
    }

    const WIRE: [(&str, &str, bool, &str); 10] = [
        (
            "claude-opus-5-5-high",
            "medium",
            true,
            r#"{"model":"claude-opus-5-5-high","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"include_thoughts":true,"thinking_budget":32768}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"},"toolConfig":{"functionCallingConfig":{"mode":"VALIDATED"}},"tools":[{"functionDeclarations":[{"description":"Reads","name":"Read","parametersJsonSchema":{"properties":{"file_path":{"type":"string"}},"type":"object"}}]}]},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "claude-sonnet-5-5-thinking",
            "low",
            false,
            r#"{"model":"claude-sonnet-5-5-thinking","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"include_thoughts":true,"thinking_budget":8192}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "claude-sonnet-5-5",
            "high",
            true,
            r#"{"model":"claude-sonnet-5-5","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"},"toolConfig":{"functionCallingConfig":{"mode":"VALIDATED"}},"tools":[{"functionDeclarations":[{"description":"Reads","name":"Read","parametersJsonSchema":{"properties":{"file_path":{"type":"string"}},"type":"object"}}]}]},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-3.8-flash-high",
            "medium",
            true,
            r#"{"model":"gemini-3.8-flash-high","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"},"tools":[{"functionDeclarations":[{"description":"Reads","name":"Read","parametersJsonSchema":{"properties":{"file_path":{"type":"string"}},"type":"object"}}]}]},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-4-argon",
            "low",
            false,
            r#"{"model":"gemini-4-argon","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true,"thinkingLevel":"low"}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-4-argon",
            "max",
            false,
            r#"{"model":"gemini-4-argon","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true,"thinkingLevel":"high"}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-2.5-flash",
            "medium",
            false,
            r#"{"model":"gemini-2.5-flash","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true,"thinkingBudget":12288}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-2.5-pro",
            "xhigh",
            false,
            r#"{"model":"gemini-2.5-pro","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true,"thinkingBudget":32768}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gemini-2.0-lite-minimal",
            "high",
            false,
            r#"{"model":"gemini-2.0-lite-minimal","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000,"thinkingConfig":{"includeThoughts":true,"thinkingBudget":4096}},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"}},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
        (
            "gpt-oss-120b-medium",
            "high",
            true,
            r#"{"model":"gpt-oss-120b-medium","project":"account-1","request":{"contents":[{"parts":[{"text":"hello"}],"role":"user"}],"generationConfig":{"maxOutputTokens":64000},"sessionId":"SESSION","systemInstruction":{"parts":[{"text":"Help the user."}],"role":"user"},"tools":[{"functionDeclarations":[{"description":"Reads","name":"Read","parametersJsonSchema":{"properties":{"file_path":{"type":"string"}},"type":"object"}}]}]},"requestId":"agent-ID","requestType":"agent","userAgent":"antigravity"}"#,
        ),
    ];

    #[test]
    fn the_body_on_the_wire_is_the_one_sent_before_the_rules_moved_to_the_provider() {
        for (model, effort, tools, wanted) in WIRE {
            let expected = json::parse(wanted).unwrap_or(Value::Null);
            assert_eq!(
                canon(&sent_at_most(model, effort, tools, 64_000)),
                canon(&expected),
                "{model} {effort}"
            );
        }
    }

    #[test]
    fn a_small_output_grows_past_the_thinking_budget() {
        let claude = sent_at_most("claude-opus-5-5-high", "low", false, 8192);
        assert_eq!(
            canon(claude.at("request").at("generationConfig")).to_json(),
            r#"{"maxOutputTokens":40960,"thinkingConfig":{"include_thoughts":true,"thinking_budget":32768}}"#
        );
        let gemini = sent_at_most("gemini-4-argon", "low", false, 8192);
        assert_eq!(
            canon(gemini.at("request").at("generationConfig")).to_json(),
            r#"{"maxOutputTokens":8192,"thinkingConfig":{"includeThoughts":true,"thinkingLevel":"low"}}"#
        );
    }

    #[test]
    fn the_browser_asks_google_for_offline_access_with_pkce() {
        let (config, env) = signed(&[
            (200, TOKENS),
            (200, r#"{"cloudaicompanionProject":"proj-1"}"#),
        ]);
        assert!(config.is_ok());
        let url = env.host.opened.borrow()[0].0.clone();
        assert!(url.starts_with(&format!("{AUTHORIZE}?client_id={CLIENT}")));
        for wanted in [
            "redirect_uri=http%3A%2F%2Flocalhost%3A51121%2Foauth-callback".to_string(),
            "scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcloud-platform+".to_string(),
            format!(
                "code_challenge={}&code_challenge_method=S256&state=r2x32&access_type=offline&prompt=consent",
                challenge("r1x64")
            ),
        ] {
            assert!(url.contains(&wanted), "{wanted}");
        }
    }

    #[test]
    fn the_code_and_the_refresh_token_go_to_google_as_a_form() {
        let (config, env) = signed(&[
            (200, TOKENS),
            (200, r#"{"cloudaicompanionProject":"proj-1"}"#),
        ]);
        assert!(config.is_ok());
        let first = env.host.first();
        assert_eq!(first.url, TOKEN);
        assert!(first.body.contains("grant_type=authorization_code"));
        assert!(first.body.contains("code_verifier=r1x64"));
        assert!(first.body.contains(&format!("client_secret={SECRET}")));
        let previous = Tokens {
            access_token: "a".to_string(),
            refresh_token: "r0".to_string(),
            ..Tokens::default()
        };
        let refreshed = Antigravity
            .refresh(&env.ctx(), &previous)
            .unwrap_or_else(|| panic!("no form"));
        assert_eq!(refreshed.url, TOKEN);
        assert_eq!(refreshed.content_type, "application/x-www-form-urlencoded");
        assert!(
            refreshed
                .body
                .contains("grant_type=refresh_token&refresh_token=r0")
        );
        assert!(refreshed.body.contains(&format!("client_id={CLIENT}")));
    }

    #[test]
    fn a_refresh_keeps_the_project_the_refresh_token_and_the_email() {
        let previous = Tokens {
            access_token: "old".to_string(),
            refresh_token: "r0".to_string(),
            account_id: "proj-1".to_string(),
            email: Some("me@example.com".to_string()),
            ..Tokens::default()
        };
        let now = 1_795_000_000_000;
        let answer = |status: u16, body: &str, previous: Option<&Tokens>| {
            Antigravity.tokens(
                &env().ctx(),
                &TokenAnswer {
                    status,
                    body,
                    previous,
                    now_ms: now,
                },
            )
        };
        let fresh = answer(
            200,
            r#"{"access_token":"new","expires_in":3599}"#,
            Some(&previous),
        )
        .unwrap_or_default();
        assert_eq!(
            (fresh.access_token.as_str(), fresh.refresh_token.as_str()),
            ("new", "r0")
        );
        assert_eq!(fresh.account_id, "proj-1");
        assert_eq!(fresh.email.as_deref(), Some("me@example.com"));
        assert!(fresh.expires_at.is_some());
        assert!(answer(400, r#"{"error":"invalid_grant"}"#, Some(&previous)).is_err());
        assert!(answer(200, r#"{"access_token":"a"}"#, None).is_err());
    }

    #[test]
    fn the_project_is_read_as_a_name_or_an_object_and_otherwise_onboarded() {
        let project = |loaded: &str| account(&[(200, TOKENS), (200, loaded)]);
        assert_eq!(
            project(r#"{"cloudaicompanionProject":"p-1"}"#).as_deref(),
            Some("p-1")
        );
        assert_eq!(
            project(r#"{"cloudaicompanionProject":{"id":"p-2"}}"#).as_deref(),
            Some("p-2")
        );
        for empty in [r#"{"cloudaicompanionProject":""}"#, "{}"] {
            let (_, env) = signed(&[(200, TOKENS), (200, empty)]);
            assert_eq!(sent_urls(&env)[2], ONBOARD);
        }
    }

    #[test]
    fn onboarding_takes_the_default_tier_and_waits_until_done() {
        let legacy =
            r#"{"allowedTiers":[{"id":"legacy-tier"},{"id":"standard-tier","isDefault":true}]}"#;
        assert_eq!(tier(&onboarded_with(legacy)), "standard-tier");
        assert_eq!(
            tier(&onboarded_with(
                r#"{"allowedTiers":[{"id":"legacy-tier"}]}"#
            )),
            "legacy-tier"
        );
        assert_eq!(
            tier(&onboarded_with(r#"{"currentTier":{"id":"g1-pro-tier"}}"#)),
            "g1-pro-tier"
        );
        let env = onboarded_with("{}");
        assert_eq!(tier(&env), "free-tier");
        let body = json::parse(&env.host.sent.borrow()[2].body).unwrap_or(Value::Null);
        assert_eq!(body.at("metadata").text("ide_type"), "ANTIGRAVITY");
        assert!(env.host.waits.borrow().is_empty());
    }

    #[test]
    fn an_account_without_a_project_is_onboarded_until_done() {
        let (config, env) = signed(&[
            (200, TOKENS),
            (
                200,
                r#"{"allowedTiers":[{"id":"free-tier","isDefault":true}]}"#,
            ),
            (200, r#"{"done":false}"#),
            (
                200,
                r#"{"done":true,"response":{"cloudaicompanionProject":{"id":"proj-2"}}}"#,
            ),
            (404, ""),
        ]);
        let auth = config
            .unwrap_or_else(|e| panic!("{e}"))
            .auth
            .unwrap_or_default();
        assert_eq!(auth.account_id, "proj-2");
        assert_eq!(auth.email, None);
        assert!(
            env.host.sent.borrow()[2]
                .body
                .contains(r#""tier_id":"free-tier""#)
        );
        assert_eq!(*env.host.waits.borrow(), vec![5]);
    }

    #[test]
    fn without_any_project_the_shared_default_is_used() {
        let found = account(&[(200, TOKENS), (500, ""), (500, ""), (500, "")]);
        assert_eq!(found.as_deref(), Some("rising-fact-p41fc"));
    }

    #[test]
    fn a_sign_in_finds_the_accounts_project_and_email() {
        let (config, env) = signed(&[
            (200, TOKENS),
            (
                200,
                r#"{"cloudaicompanionProject":"proj-1","currentTier":{"id":"free-tier"}}"#,
            ),
            (200, r#"{"email":"me@example.com"}"#),
        ]);
        let auth = config
            .unwrap_or_else(|e| panic!("{e}"))
            .auth
            .unwrap_or_default();
        assert_eq!(
            (auth.access_token.as_str(), auth.account_id.as_str()),
            ("a", "proj-1")
        );
        assert_eq!(auth.email.as_deref(), Some("me@example.com"));
        assert_eq!(sent_urls(&env), vec![TOKEN, LOAD, USERINFO]);
        let (config, _) = signed(&[
            (200, TOKENS),
            (200, r#"{"cloudaicompanionProject":"p"}"#),
            (200, r#"{"id":"1"}"#),
        ]);
        assert_eq!(config.ok().and_then(|c| c.auth).and_then(|a| a.email), None);
    }

    #[test]
    fn a_refused_code_fails_the_sign_in_and_tells_the_browser() {
        let (config, env) = signed(&[(400, r#"{"error":"invalid_grant"}"#)]);
        assert!(config.is_err());
        assert!(env.host.answered.borrow()[0].starts_with("failed"));
    }

    #[test]
    fn a_turn_goes_to_the_daily_host_for_the_accounts_project() {
        let config = account_config();
        assert!(Antigravity.check(&config).is_ok());
        let request = encode(
            &Antigravity,
            &env(),
            &turn("gemini-3.8-flash-high", "high", false, 64_000),
            None,
            &config,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            request.url,
            "https://daily-cloudcode-pa.googleapis.com/v1internal:streamGenerateContent?alt=sse"
        );
        assert_eq!(header(&request.headers, "authorization"), Some("Bearer a"));
        assert!(header(&request.headers, "user-agent").is_some_and(|agent| {
            agent.starts_with("antigravity/hub/2.24.0 (aidev_client; os_type=linux; arch=amd64)")
        }));
        assert_eq!(request.body.text("model"), "gemini-3.8-flash-high");
        assert_eq!(request.body.text("project"), "account-1");
    }

    #[test]
    fn a_credential_without_a_project_asks_for_a_new_sign_in() {
        let mut without = signed_in();
        if let Some(auth) = without.auth.as_mut() {
            auth.account_id.clear();
        }
        assert!(
            Antigravity
                .check(&without)
                .is_err_and(|e| e.contains("project"))
        );
    }

    #[test]
    fn an_empty_catalog_falls_back_to_the_known_models() {
        let env = env();
        let config = signed_in();
        for value in [r#"{"models":{}}"#, "{}"] {
            let listed = page(&config, value);
            assert!(listed.is_empty());
            let found = Antigravity.finish(&env.ctx(), &config, listed);
            assert_eq!(found.len(), 7);
        }
        assert!(Antigravity.routing().serves_all);
    }

    #[test]
    fn the_catalog_is_asked_for_the_accounts_project() {
        let mut config = signed_in();
        if let Some(auth) = config.auth.as_mut() {
            auth.access_token = "tok".to_string();
        }
        let call = Antigravity
            .catalog(&env().ctx(), &config, "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(
            call.url,
            "https://daily-cloudcode-pa.googleapis.com/v1internal:fetchAvailableModels"
        );
        assert_eq!(call.body.as_deref(), Some(r#"{"project":"proj-1"}"#));
        assert_eq!(header(&call.headers, "authorization"), Some("Bearer tok"));
    }

    #[test]
    fn a_map_of_models_lists_ids_names_and_limits_without_the_editors_own() {
        let models = page(
            &signed_in(),
            r#"{"models":{"gemini-3.8-flash-high":{"displayName":"Gemini 3.8 Flash (High)","maxTokens":1048576,"maxOutputTokens":65536},"claude-opus-5-5-high":{"displayName":"Claude Opus 5.5"},"chat_20706":{},"tab_flash_lite_preview":{},"gemini-3-pro-image":{}}}"#,
        );
        let mut ids: Vec<&str> = models.iter().map(|m| m.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(
            ids,
            vec![
                "antigravity-subscription:claude-opus-5-5-high",
                "antigravity-subscription:gemini-3.8-flash-high"
            ]
        );
        let gemini = models
            .iter()
            .find(|m| m.id.ends_with(":gemini-3.8-flash-high"))
            .unwrap_or_else(|| panic!("missing"));
        assert_eq!(gemini.label, "Gemini 3.8 Flash (High)");
        assert_eq!(gemini.window, Some(1_048_576));
        assert_eq!(
            gemini
                .capabilities
                .as_ref()
                .and_then(|c| c.max_output_tokens),
            Some(65_536)
        );
    }

    #[test]
    fn a_list_of_models_is_read_too() {
        let models = page(
            &signed_in(),
            r#"{"models":[{"name":"models/gpt-oss-120b-medium"}]}"#,
        );
        assert_eq!(models[0].id, "antigravity-subscription:gpt-oss-120b-medium");
        assert!(
            models[0]
                .capabilities
                .as_ref()
                .is_some_and(|c| !c.reasoning)
        );
        assert!(page(&signed_in(), "{}").is_empty());
    }

    #[test]
    fn each_bucket_reports_the_share_of_its_quota_already_used() {
        let value = json::parse(
            r#"{"groups":[{"buckets":[{"bucketId":"gemini-pro","displayName":"Gemini Pro","quotaInfo":{"remainingFraction":0.75,"resetTime":"2026-11-29T00:00:00Z"}},{"bucketId":"unmetered","quotaInfo":{}}]}]}"#,
        )
        .unwrap_or(Value::Null);
        let usage = Antigravity
            .windows(&env().ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.windows.len(), 1);
        let first = &usage.windows[0];
        assert_eq!(
            (first.label.as_str(), first.used_percent),
            ("Gemini Pro", 25.0)
        );
        assert_eq!(first.resets_at.as_deref(), Some("2026-11-29T00:00:00Z"));
        assert!(
            Antigravity
                .windows(&env().ctx(), &Value::Array(Vec::new()), "pt-BR")
                .is_err()
        );
        let call = Antigravity
            .limits(&env().ctx(), &signed_in())
            .unwrap_or_else(|| panic!("no call"));
        assert!(call.url.ends_with("/v1internal:retrieveUserQuotaSummary"));
        assert!(Antigravity.limits(&env().ctx(), &keyed("AIza-1")).is_none());
    }

    #[test]
    fn a_gemini_api_key_streams_from_the_models_own_path_with_the_bare_request() {
        let config = keyed("AIza-1");
        let request = encode(
            &Antigravity,
            &env(),
            &turn("model-1", "high", false, 64_000),
            None,
            &config,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            request.url,
            "https://generativelanguage.googleapis.com/v1beta/models/model-1:streamGenerateContent?alt=sse"
        );
        assert_eq!(header(&request.headers, "x-goog-api-key"), Some("AIza-1"));
        assert_eq!(header(&request.headers, "authorization"), None);
        for absent in [
            "project",
            "model",
            "request",
            "requestId",
            "userAgent",
            "requestType",
            "sessionId",
        ] {
            assert_eq!(request.body.at(absent), &Value::Null, "{absent}");
        }
        assert!(request.body.at("contents").as_array().is_some());
        assert!(request.body.at("generationConfig").is_object());
        assert_eq!(
            request.body.at("systemInstruction").list("parts")[0].text("text"),
            "Help the user."
        );
        assert!(Antigravity.check(&config).is_ok());
    }

    #[test]
    fn a_gemini_api_key_lists_the_gemini_models_page_by_page() {
        let gemini = keyed("AIza-1");
        let env = env();
        let first = Antigravity
            .catalog(&env.ctx(), &gemini, "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(
            first.url,
            "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000"
        );
        assert_eq!(header(&first.headers, "x-goog-api-key"), Some("AIza-1"));
        assert_eq!(header(&first.headers, "accept"), Some("application/json"));
        let second = Antigravity
            .catalog(&env.ctx(), &gemini, "t 2")
            .unwrap_or_else(|| panic!("no call"));
        assert!(second.url.ends_with("models?pageSize=1000&pageToken=t%202"));
        let listed = json::parse(
            r#"{"models":[{"name":"models/gemini-4-neon","displayName":"Gemini 4 Neon","inputTokenLimit":1048576,"outputTokenLimit":65536,"thinking":true,"supportedGenerationMethods":["generateContent","streamGenerateContent"]},{"name":"models/gemini-embedding-2","supportedGenerationMethods":["embedContent"]},{"name":"models/gemini-3.1-flash-lite-image","supportedGenerationMethods":["streamGenerateContent"]},{"name":"models/gemma-4","supportedGenerationMethods":["streamGenerateContent"]}],"nextPageToken":"t2"}"#,
        )
        .unwrap_or(Value::Null);
        let found = Antigravity
            .page(&env.ctx(), &gemini, &listed)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(found.next.as_deref(), Some("t2"));
        assert_eq!(found.models.len(), 1);
        assert_eq!(
            (found.models[0].label.as_str(), found.models[0].window),
            ("Gemini 4 Neon", Some(1_048_576))
        );
        assert!(found.models[0].id.ends_with(":gemini-4-neon"));
        assert!(Antigravity.page(&env.ctx(), &gemini, &Value::Null).is_err());
        let none = Antigravity.finish(&env.ctx(), &gemini, Vec::new());
        assert!(none.is_empty());
    }

    #[test]
    fn google_search_grounding_is_only_on_when_asked_for_with_a_key() {
        let search = sdk::ToolSpec {
            name: "WebSearch".to_string(),
            description: "Searches".to_string(),
            schema: Value::Object(Vec::new()),
        };
        let with_search = |setting: &str| {
            let mut env = Env::new(Antigravity.settings(), FakeHost::default());
            env.settings = std::mem::take(&mut env.settings).with("web_search", setting);
            let asked = Turn {
                tools: vec![search.clone(), read()],
                ..turn("gemini-3.8-flash", "high", true, 64_000)
            };
            encode(&Antigravity, &env, &asked, None, &keyed("AIza-1"))
                .map(|request| request.body)
                .unwrap_or_else(|e| panic!("{e}"))
        };
        let grounded = with_search("google");
        let tools = grounded.list("tools");
        assert_eq!(tools.len(), 2);
        assert!(tools[0].at("googleSearch").is_object());
        assert_eq!(
            tools[1].list("functionDeclarations")[0].text("name"),
            "Read"
        );
        assert_eq!(
            grounded
                .at("toolConfig")
                .at("includeServerSideToolInvocations"),
            &Value::Bool(true)
        );
        let plain = with_search("app");
        assert_eq!(plain.at("toolConfig"), &Value::Null);
        assert!(plain.list("tools")[0].at("googleSearch") == &Value::Null);
    }

    #[test]
    fn a_model_the_catalog_names_keeps_its_effort_free_of_the_provider() {
        let model = model_of(ID, "gemini-4-argon-high", sdk::Capabilities::default());
        let request = encode(
            &Antigravity,
            &env(),
            &turn("gemini-4-argon-high", "max", false, 64_000),
            Some(&model),
            &account_config(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let thinking = request
            .body
            .at("request")
            .at("generationConfig")
            .at("thinkingConfig");
        assert_eq!(thinking.to_json(), r#"{"includeThoughts":true}"#);
    }
}
