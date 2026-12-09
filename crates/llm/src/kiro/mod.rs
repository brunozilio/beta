mod auth;
mod idc;
mod limits;
mod models;
mod sign_in;

use crate::jv::{Jv, parse};
use crate::obj;
use crate::prices::bedrock::bedrock;
use crate::prices::openai::openai;
use crate::prices::{PRICE_DATE, merge};
use crate::support::{bearer, pair, refreshable, regional, text_field};
use crate::wires::event_stream;
use crate::wires::{Hooks, Wire, classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Account, Call, Config, Ctx, EncodeInput, Event, Form, Frame, Framing, Hit, Info, Model,
    Page, Plan, PlanLimits, Pricing, Provider, Refusal, Refused, Request, Routing, Session,
    Setting, State, TokenAnswer, Tokens, Turn, WebSearch,
};

pub const ID: &str = "kiro-subscription";
const CHAT: &str = "AmazonCodeWhispererStreamingService.GenerateAssistantResponse";
const MODELS: &str = "KiroControlPlaneBearerService.ListAvailableModels";
const SEARCH: &str = "AmazonCodeWhispererStreamingService.InvokeMCP";
const USAGE: &str = "AmazonCodeWhispererService.GetUsageLimits";
pub(crate) const PROFILES: &str = "AmazonCodeWhispererService.ListAvailableProfiles";

const fn setting(key: &'static str, default: &'static str, description: &'static str) -> Setting {
    Setting {
        key,
        default,
        description,
    }
}

const SETTINGS: [Setting; 18] = [
    setting(
        "user_agent_streaming",
        "aws-sdk-rust/1.10.0 ua/2.1 api/codewhispererstreaming/0.1.19636 os/macos lang/rust/1.94.1 md/appVersion-3.6.0 app/AmazonQ-For-CLI",
        "The user agent of the streaming API",
    ),
    setting(
        "user_agent_runtime",
        "aws-sdk-rust/1.10.0 ua/2.1 api/codewhispererruntime/0.1.19636 os/macos lang/rust/1.94.1 md/appVersion-3.6.0 app/AmazonQ-For-CLI",
        "The user agent of the runtime API",
    ),
    setting(
        "portal_url",
        "https://app.kiro.dev/signin",
        "Where the portal sign-in starts",
    ),
    setting(
        "token_url",
        "https://prod.us-east-1.auth.desktop.kiro.dev/oauth/token",
        "Where tokens are issued and renewed",
    ),
    setting(
        "refresh_url",
        "https://prod.us-east-1.auth.desktop.kiro.dev/refreshToken",
        "Where portal tokens are renewed",
    ),
    setting(
        "builder_id_url",
        "https://view.awsapps.com/start",
        "The Builder ID start URL",
    ),
    setting(
        "oidc_url",
        "https://oidc.{region}.amazonaws.com",
        "The OIDC service, with {region}",
    ),
    setting(
        "q_url",
        "https://q.{region}.amazonaws.com/",
        "The Q service, with {region}",
    ),
    setting(
        "runtime_url",
        "https://runtime.{region}.kiro.dev",
        "The runtime service, with {region}",
    ),
    setting(
        "management_url",
        "https://management.{region}.kiro.dev",
        "The management service, with {region}",
    ),
    setting(
        "scopes",
        "codewhisperer:completions codewhisperer:analysis codewhisperer:conversations",
        "The OAuth scopes, separated by spaces",
    ),
    setting(
        "callback_port",
        "49153",
        "The port the sign-in listens on (0 picks a free one)",
    ),
    setting(
        "callback_path",
        "/oauth/callback",
        "The path the sign-in returns to",
    ),
    setting(
        "organization_redirect",
        "http://127.0.0.1:{port}/oauth/callback",
        "Where the organization sign-in returns, with {port}",
    ),
    setting("region", "us-east-1", "The default region"),
    setting(
        "profile_regions",
        "us-east-1 eu-central-1",
        "The regions searched for profiles, separated by spaces",
    ),
    setting(
        "client_name",
        "Kiro CLI",
        "The name the OIDC client registers with",
    ),
    setting("origin", "KIRO_CLI", "The origin sent"),
];

pub struct Kiro;

fn region_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn region(ctx: &Ctx, arn: &str) -> String {
    let found = arn.split(':').nth(3).unwrap_or("");
    if region_name(found) {
        found.to_string()
    } else {
        ctx.settings.get("region").to_string()
    }
}

fn runtime(ctx: &Ctx, arn: &str) -> String {
    regional(ctx.settings.get("runtime_url"), &region(ctx, arn))
}

fn management(ctx: &Ctx, arn: &str) -> String {
    regional(ctx.settings.get("management_url"), &region(ctx, arn))
}

fn signed(ctx: &Ctx, token: &str, target: &str) -> Vec<(String, String)> {
    let agent = if target.starts_with("AmazonCodeWhispererStreamingService.") {
        ctx.settings.get("user_agent_streaming")
    } else {
        ctx.settings.get("user_agent_runtime")
    };
    vec![
        bearer(token),
        pair("content-type", "application/x-amz-json-1.0"),
        pair("x-amz-target", target),
        pair("user-agent", agent),
        pair("x-amz-user-agent", agent),
    ]
}

fn strip(message: &mut Value, ctx: &Ctx) {
    let Some(input) = message.field_mut("userInputMessage") else {
        return;
    };
    let Some(id) = input.at("modelId").as_str().map(str::to_string) else {
        return;
    };
    let prefix = format!("{ID}:");
    let bare = id.strip_prefix(&prefix).unwrap_or(&id).to_string();
    input.set("modelId", Value::String(bare));
    input.set(
        "origin",
        Value::String(ctx.settings.get("origin").to_string()),
    );
}

struct KiroHooks<'a, 'b> {
    ctx: &'a Ctx<'b>,
}

impl Hooks for KiroHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::EventStream
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Kiro.headers(self.ctx, config)
    }

    fn shape(
        &self,
        model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        _turn: &Turn,
    ) -> Result<(), String> {
        if let Some(state) = body.field_mut("conversationState") {
            if let Some(current) = state.field_mut("currentMessage") {
                strip(current, self.ctx);
            }
            if let Some(Value::Array(history)) = state.field_mut("history") {
                history.iter_mut().for_each(|each| strip(each, self.ctx));
            }
        }
        body.remove("output_config");
        models::pick_effort(model, body, effort);
        Ok(())
    }

    fn bind(&self, config: &Config, mut body: Value) -> Value {
        if config.auth.is_some() {
            body.set("profileArn", Value::String(config.account().to_string()));
        }
        body
    }
}

fn person(ctx: &Ctx, auth: &Tokens) -> (Option<String>, Option<String>) {
    let config = Config {
        auth: Some(auth.clone()),
        ..Config::default()
    };
    let Some(call) = Kiro.limits(ctx, &config) else {
        return (None, None);
    };
    let mut asked = parse(call.body.as_deref().unwrap_or("{}")).unwrap_or(Value::Null);
    asked.set("isEmailRequired", Value::Bool(true));
    let Ok(reached) = ctx.http.post(&call.url, &call.headers, &asked.to_json()) else {
        return (None, None);
    };
    let info = if reached.status == 200 {
        parse(&reached.body).map(|value| value.at("userInfo").clone())
    } else {
        None
    };
    let Some(info) = info else {
        return (None, None);
    };
    let email =
        text_field(&info, "email").filter(|email| email.contains('@') && email.len() <= 254);
    (email, text_field(&info, "userId"))
}

impl Provider for Kiro {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Kiro Subscription",
            label: "Kiro",
            access: Access::Browser,
            rank: 70,
            window: 200_000,
            framing: Framing::Binary,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        &SETTINGS
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        if refreshable(config)?.account_id.is_empty() {
            return Err("Kiro profile ARN is missing; sign in again".to_string());
        }
        Ok(())
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        runtime(ctx, config.account())
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        signed(ctx, config.access_token(), CHAT)
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(&KiroHooks { ctx }, input, ctx.random)?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(event_stream::classify, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Option<Call> {
        let arn = config.account();
        let mut body = obj! { "origin" => ctx.settings.get("origin"), "profileArn" => arn };
        if !after.is_empty() {
            body.set("nextToken", Value::String(after.to_string()));
        }
        Some(Call {
            url: format!("{}/", management(ctx, arn)),
            headers: signed(ctx, config.access_token(), MODELS),
            body: Some(body.to_json()),
        })
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        models::page(value).ok_or_else(|| "model catalog has no model array".to_string())
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        let mut auth = sign_in::sign_in(ctx)?;
        let (email, subject) = person(ctx, &auth);
        auth.email = email;
        auth.subject = subject;
        Ok(Config {
            auth: Some(auth),
            ..Config::default()
        })
    }

    fn routing(&self) -> Routing {
        Routing {
            owns: Vec::new(),
            serves_all: false,
            aliases: Vec::new(),
            tier_models: vec![
                ("main", "claude-opus-5.5"),
                ("plan", "claude-opus-5.5"),
                ("explore", "claude-haiku-4.5"),
                ("small", "claude-haiku-4.5"),
                ("background", "claude-haiku-4.5"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: merge(vec![bedrock(), openai()]),
            prefixes: vec!["global.", "us.", "eu.", "apac.", "anthropic.", "openai."],
            date: PRICE_DATE,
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

    fn web_search(&self) -> Option<&dyn WebSearch> {
        Some(self)
    }

    fn account(&self) -> Option<&dyn Account> {
        Some(self)
    }
}

impl Session for Kiro {
    fn retries_after_refresh(&self, status: u16) -> bool {
        status == 401 || status == 403
    }

    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        Some(match idc::client_of(previous) {
            Some(client) => idc::refresh(ctx, &client, previous),
            None => auth::refresh(ctx, previous),
        })
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        match answer.previous.and_then(idc::client_of) {
            Some(client) => idc::tokens(&client, answer),
            None => auth::tokens(answer),
        }
    }
}

impl PlanLimits for Kiro {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        let arn = config.account();
        let mut headers = signed(ctx, config.access_token(), USAGE);
        headers.retain(|(name, _)| name != "accept");
        headers.push(pair("accept", "application/json"));
        Some(Call {
            url: regional(ctx.settings.get("q_url"), &region(ctx, arn)),
            headers,
            body: Some(
                obj! { "origin" => ctx.settings.get("origin"), "profileArn" => arn }.to_json(),
            ),
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        limits::windows(value, language)
    }
}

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

impl Account for Kiro {
    fn account_key(&self, config: &Config) -> Option<String> {
        config.auth.as_ref().and_then(|auth| auth.subject.clone())
    }

    fn account_name(&self, shown: &str) -> String {
        if shown.starts_with("arn:") {
            let rest = shown.split(':').skip(5).collect::<Vec<_>>().join(":");
            if !rest.is_empty() {
                return rest;
            }
        }
        shown.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, Kiro};
    use crate::jv::Jv;
    use crate::support::host::{Env, FakeHost, encode, header, model_of, turn_of};
    use crate::support::oauth::challenge;
    use crate::wires::testing::{assistant, text, user};
    use json::Value;
    use sdk::{
        Account, Capabilities, Config, PlanLimits, Provider, Session, TokenAnswer, Tokens, Turn,
        WebSearch,
    };

    const ARN: &str = "arn:aws:codewhisperer:eu-central-1:699475941385:profile/EHGA3GRVQMUK";
    const EAST: &str = "arn:aws:codewhisperer:us-east-1:699475941385:profile/EHGA3GRVQMUK";
    const CHAT: &str = "AmazonCodeWhispererStreamingService.GenerateAssistantResponse";
    const STREAMING: &str = "aws-sdk-rust/1.10.0 ua/2.1 api/codewhispererstreaming/0.1.19636 os/macos lang/rust/1.94.1 md/appVersion-3.6.0 app/AmazonQ-For-CLI";
    const RUNTIME: &str = "aws-sdk-rust/1.10.0 ua/2.1 api/codewhispererruntime/0.1.19636 os/macos lang/rust/1.94.1 md/appVersion-3.6.0 app/AmazonQ-For-CLI";
    const REFRESH: &str = "https://prod.us-east-1.auth.desktop.kiro.dev/refreshToken";
    const TOKEN: &str = "https://prod.us-east-1.auth.desktop.kiro.dev/oauth/token";
    const NOW: i64 = 1_795_000_000_000;
    const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

    fn env() -> Env {
        Env::new(Kiro.settings(), FakeHost::default())
    }

    fn signed_in(arn: &str) -> Config {
        Config {
            auth: Some(Tokens {
                access_token: "a".to_string(),
                refresh_token: "r".to_string(),
                account_id: arn.to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        }
    }

    fn json_of(text: &str) -> Value {
        json::parse(text).unwrap_or(Value::Null)
    }

    fn listed(text: &str) -> Vec<sdk::Model> {
        Kiro.page(&env().ctx(), &signed_in(ARN), &json_of(text))
            .map(|page| page.models)
            .unwrap_or_default()
    }

    fn levels(model: &sdk::Model) -> Vec<String> {
        model
            .capabilities
            .as_ref()
            .map(|caps| caps.reasoning_levels.clone())
            .unwrap_or_default()
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|each| (*each).to_string()).collect()
    }

    fn answer(status: u16, body: &str, previous: Option<&Tokens>) -> Result<Tokens, String> {
        Kiro.tokens(
            &env().ctx(),
            &TokenAnswer {
                status,
                body,
                previous,
                now_ms: NOW,
            },
        )
    }

    fn sent(chosen: &sdk::Model, effort: &str) -> Value {
        let body = encode(
            &Kiro,
            &env(),
            &turn_of(chosen.bare_id(), effort),
            Some(chosen),
            &signed_in(ARN),
        )
        .map(|request| request.body)
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(body.at("output_config"), &Value::Null);
        body.at("additionalModelRequestFields").clone()
    }

    fn model(id: &str) -> sdk::Model {
        model_of(ID, id, Capabilities::default())
    }

    fn schema(field: &str, found: &[&str]) -> String {
        let listed: Vec<String> = found.iter().map(|level| format!("\"{level}\"")).collect();
        format!(
            r#"{{"properties":{{"{field}":{{"properties":{{"effort":{{"enum":[{}]}}}}}}}}}}"#,
            listed.join(",")
        )
    }

    #[test]
    fn an_answer_keeps_the_profile_arn_and_its_lifetime() {
        let body = format!(
            r#"{{"accessToken":"a","refreshToken":"r","profileArn":"{EAST}","expiresIn":3600}}"#
        );
        let fresh = answer(200, &body, None).unwrap_or_default();
        assert_eq!(
            (fresh.access_token.as_str(), fresh.refresh_token.as_str()),
            ("a", "r")
        );
        assert_eq!(fresh.account_id, EAST);
        assert_eq!(fresh.expires_at.as_deref(), Some("2026-11-18T12:06:40Z"));
    }

    #[test]
    fn a_refresh_keeps_what_the_answer_omits_and_failures_sign_out() {
        let previous = Tokens {
            access_token: "old".to_string(),
            refresh_token: "r0".to_string(),
            account_id: EAST.to_string(),
            ..Tokens::default()
        };
        let request = Kiro
            .refresh(&env().ctx(), &previous)
            .unwrap_or_else(|| panic!("no form"));
        assert_eq!(request.url, REFRESH);
        assert_eq!(request.content_type, "application/json");
        assert_eq!(request.body, r#"{"refreshToken":"r0"}"#);
        let fresh = answer(200, r#"{"accessToken":"new"}"#, Some(&previous)).unwrap_or_default();
        assert_eq!(
            (fresh.refresh_token.as_str(), fresh.account_id.as_str()),
            ("r0", EAST)
        );
        assert!(answer(401, "{}", Some(&previous)).is_err());
        assert!(answer(200, r#"{"accessToken":"a","refreshToken":"r"}"#, None).is_err());
    }

    #[test]
    fn the_profile_arn_picks_the_region_of_both_services() {
        let env = env();
        assert_eq!(
            Kiro.base(&env.ctx(), &signed_in(ARN)),
            "https://runtime.eu-central-1.kiro.dev"
        );
        let call = Kiro
            .catalog(&env.ctx(), &signed_in(ARN), "")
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
            ..turn_of("kiro-subscription:claude-sonnet-4.5", "high")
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
    fn a_turn_asks_a_thinking_model_for_its_effort_beside_the_conversation() {
        assert_eq!(
            sent(&model("claude-opus-4.6"), "xhigh").to_json(),
            r#"{"output_config":{"effort":"high"}}"#
        );
        assert_eq!(sent(&model("claude-sonnet-4.5"), "high"), Value::Null);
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
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(header(&catalog.headers, "user-agent"), Some(RUNTIME));
        assert_eq!(
            header(&catalog.headers, "x-amz-target"),
            Some("KiroControlPlaneBearerService.ListAvailableModels")
        );
    }

    #[test]
    fn a_page_lists_ids_names_and_limits() {
        let page = Kiro
            .page(
                &env().ctx(),
                &Config::default(),
                &json_of(
                    r#"{"defaultModel":{"modelId":"auto"},"models":[{"modelId":"auto","modelName":"auto","tokenLimits":{"maxInputTokens":1000000,"maxOutputTokens":64000}},{"modelId":"glm-5","modelName":"glm-5","tokenLimits":{"maxInputTokens":200000}},{"modelName":"nameless"}],"nextToken":"n2"}"#,
                ),
            )
            .unwrap_or_else(|e| panic!("{e}"));
        let ids: Vec<&str> = page.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["kiro-subscription:auto", "kiro-subscription:glm-5"]
        );
        assert_eq!(page.models[0].window, Some(1_000_000));
        assert_eq!(
            page.models[0]
                .capabilities
                .as_ref()
                .and_then(|c| c.max_output_tokens),
            Some(64_000)
        );
        assert_eq!(page.next.as_deref(), Some("n2"));
        assert!(
            Kiro.page(&env().ctx(), &Config::default(), &json_of("{}"))
                .is_err()
        );
    }

    #[test]
    fn the_catalog_offers_the_efforts_each_model_accepts() {
        let declared = schema("output_config", &["low", "medium", "high", "max"]);
        let models = listed(&format!(
            r#"{{"models":[{{"modelId":"claude-opus-4.6","additionalModelRequestFieldsSchema":{declared}}},{{"modelId":"claude-opus-4.8"}},{{"modelId":"claude-sonnet-4.5"}},{{"modelId":"claude-haiku-4.5"}},{{"modelId":"auto"}}]}}"#
        ));
        assert_eq!(
            levels(&models[0]),
            strings(&["low", "medium", "high", "max"])
        );
        assert_eq!(levels(&models[1]), strings(&EFFORTS));
        assert!(models[2..].iter().all(|each| levels(each).is_empty()));
    }

    #[test]
    fn the_request_names_the_cli_the_account_and_the_page() {
        let env = env();
        let body = |after: &str| {
            let call = Kiro
                .catalog(&env.ctx(), &signed_in("arn:p"), after)
                .unwrap_or_else(|| panic!("no call"));
            json_of(call.body.as_deref().unwrap_or("{}"))
        };
        assert_eq!(
            body("").to_json(),
            r#"{"origin":"KIRO_CLI","profileArn":"arn:p"}"#
        );
        assert_eq!(body("n2").text("nextToken"), "n2");
    }

    #[test]
    fn each_effort_goes_to_the_output_config_of_a_claude_model() {
        for effort in EFFORTS {
            let wanted = format!(r#"{{"output_config":{{"effort":"{effort}"}}}}"#);
            assert_eq!(sent(&model("claude-opus-4.8"), effort).to_json(), wanted);
        }
    }

    #[test]
    fn an_effort_the_model_lacks_falls_to_the_next_one_below() {
        let sonnet = model("claude-sonnet-4.6");
        assert_eq!(
            sent(&sonnet, "xhigh").to_json(),
            r#"{"output_config":{"effort":"high"}}"#
        );
        assert_eq!(
            sent(&sonnet, "max").to_json(),
            r#"{"output_config":{"effort":"max"}}"#
        );
    }

    #[test]
    fn the_schema_of_the_catalog_names_the_field_and_the_levels() {
        let gpt = schema(
            "reasoning",
            &["none", "low", "medium", "high", "xhigh", "max"],
        );
        let opus = r#"{"properties":{"output_config":{"properties":{"effort":{"enum":["low","high"]}}},"thinking":{"properties":{"type":{"enum":["adaptive","disabled"]}}}}}"#;
        let models = listed(&format!(
            r#"{{"models":[{{"modelId":"gpt-5.6-sol","additionalModelRequestFieldsSchema":{gpt}}},{{"modelId":"claude-opus-5","additionalModelRequestFieldsSchema":{opus}}},{{"modelId":"glm-5","additionalModelRequestFieldsSchema":{{"properties":{{}}}}}}]}}"#
        ));
        assert_eq!(
            sent(&models[0], "low").to_json(),
            r#"{"reasoning":{"effort":"low"}}"#
        );
        assert_eq!(
            sent(&models[1], "medium").to_json(),
            r#"{"output_config":{"effort":"low"}}"#
        );
        let plain = models[2].capabilities.clone().unwrap_or_default();
        assert!(!plain.reasoning && plain.reasoning_levels.is_empty());
    }

    #[test]
    fn models_without_effort_controls_get_no_extra_fields() {
        for id in [
            "claude-sonnet-4.5",
            "claude-haiku-4.5",
            "auto",
            "glm-5",
            "claude-opus-4.1",
        ] {
            assert_eq!(sent(&model(id), "high"), Value::Null, "{id}");
        }
        let unchosen = encode(&Kiro, &env(), &turn_of("m", "high"), None, &signed_in(ARN))
            .map(|request| request.body)
            .unwrap_or(Value::Null);
        assert_eq!(unchosen.at("output_config"), &Value::Null);
        assert_eq!(unchosen.at("additionalModelRequestFields"), &Value::Null);
    }

    #[test]
    fn the_known_claude_families_read_their_version() {
        let ids = [
            "claude-opus-4.6",
            "claude-opus-5",
            "claude-sonnet-5.5",
            "claude-sonnet-4.5",
            "claude-haiku-5",
        ];
        let body: Vec<String> = ids
            .iter()
            .map(|id| format!(r#"{{"modelId":"{id}"}}"#))
            .collect();
        let found: Vec<Vec<String>> = listed(&format!(r#"{{"models":[{}]}}"#, body.join(",")))
            .iter()
            .map(levels)
            .collect();
        assert_eq!(found[0], strings(&["low", "medium", "high", "max"]));
        assert_eq!(found[1], strings(&EFFORTS));
        assert_eq!(found[2], strings(&EFFORTS));
        assert!(found[3].is_empty() && found[4].is_empty());
    }

    #[test]
    fn credits_trial_and_bonus_each_become_a_window_with_their_own_reset() {
        let value = json_of(
            r#"{"daysUntilReset":7,"nextDateReset":1795456800.0,"subscriptionInfo":{"subscriptionTitle":"KIRO PRO+","type":"Q_DEVELOPER_STANDALONE_PRO_PLUS"},"usageBreakdownList":[{"resourceType":"CREDIT","displayName":"Credit","displayNamePlural":"Credits","currentUsage":412,"currentUsageWithPrecision":412.5,"usageLimit":2000,"usageLimitWithPrecision":2000.0,"freeTrialInfo":{"freeTrialStatus":"ACTIVE","currentUsageWithPrecision":50.0,"usageLimitWithPrecision":500.0,"freeTrialExpiry":1795888800},"bonuses":[{"displayName":"Welcome bonus","currentUsage":10,"usageLimit":100,"expiresAt":"2026-12-01T00:00:00Z","status":"ACTIVE"},{"displayName":"Old bonus","currentUsage":1,"usageLimit":10,"status":"EXPIRED"}]}]}"#,
        );
        let usage = Kiro
            .windows(&env().ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan.as_deref(), Some("KIRO PRO+"));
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
                    "credit",
                    "Credits · 412.5 de 2000",
                    20.625,
                    Some("2026-11-23T18:00:00Z")
                ),
                (
                    "credit_trial",
                    "Credits (teste gratuito) · 50 de 500",
                    10.0,
                    Some("2026-11-28T18:00:00Z")
                ),
                (
                    "credit_bonus_0",
                    "Welcome bonus · 10 de 100",
                    10.0,
                    Some("2026-12-01T00:00:00Z")
                ),
            ]
        );
        assert_eq!(
            usage.windows[0].starts_at.as_deref(),
            Some("2026-10-23T18:00:00Z")
        );
    }

    #[test]
    fn a_breakdown_without_a_limit_is_skipped_and_the_plan_falls_back_to_the_type() {
        let value = json_of(
            r#"{"subscriptionInfo":{"type":"Q_DEVELOPER_STANDALONE_FREE"},"usageBreakdownList":[{"resourceType":"AGENTIC_REQUEST","currentUsage":3,"usageLimit":0},{"resourceType":"AGENTIC_REQUEST","displayNamePlural":"Requests","currentUsage":30,"usageLimit":50,"nextDateReset":"2026-12-01T00:00:00Z"}]}"#,
        );
        let usage = Kiro
            .windows(&env().ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan.as_deref(), Some("Q DEVELOPER STANDALONE FREE"));
        assert_eq!(usage.windows.len(), 1);
        assert_eq!(usage.windows[0].label, "Requests · 30 de 50");
        assert!((usage.windows[0].used_percent - 60.0).abs() < 1e-9);
        assert!(
            Kiro.windows(&env().ctx(), &json_of(r#"{"message":"nope"}"#), "pt-BR")
                .is_err()
        );
    }

    #[test]
    fn the_usage_call_goes_to_the_profile_region_with_the_usage_target() {
        let arn = "arn:aws:codewhisperer:eu-central-1:1:profile/X";
        let call = Kiro
            .limits(&env().ctx(), &signed_in(arn))
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://q.eu-central-1.amazonaws.com/");
        assert_eq!(
            header(&call.headers, "x-amz-target"),
            Some("AmazonCodeWhispererService.GetUsageLimits")
        );
        assert_eq!(header(&call.headers, "accept"), Some("application/json"));
        assert_eq!(
            json_of(call.body.as_deref().unwrap_or("{}")).text("profileArn"),
            arn
        );
    }

    #[test]
    fn a_turn_goes_to_the_profiles_runtime_and_a_rejected_token_is_refreshed() {
        let request = encode(
            &Kiro,
            &env(),
            &turn_of("claude-haiku-4.5", "high"),
            None,
            &signed_in(ARN),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(request.url, "https://runtime.eu-central-1.kiro.dev/");
        assert_eq!(request.framing, sdk::Framing::Binary);
        assert_eq!(
            header(&request.headers, "content-type"),
            Some("application/x-amz-json-1.0")
        );
        let input = request
            .body
            .at("conversationState")
            .at("currentMessage")
            .at("userInputMessage");
        assert_eq!(input.text("modelId"), "claude-haiku-4.5");
        assert_eq!(input.text("content"), "Help the user.\n\nhello");
        assert_eq!(request.body.text("profileArn"), ARN);
        assert!(Kiro.retries_after_refresh(403) && Kiro.retries_after_refresh(401));
        assert!(!Kiro.retries_after_refresh(500));
        let previous = Tokens {
            access_token: "tok-1".to_string(),
            refresh_token: "ref-1".to_string(),
            account_id: ARN.to_string(),
            ..Tokens::default()
        };
        let body = format!(
            r#"{{"accessToken":"tok-2","refreshToken":"ref-2","profileArn":"{ARN}","expiresIn":3600}}"#
        );
        let fresh = answer(200, &body, Some(&previous)).unwrap_or_default();
        assert_eq!(fresh.refresh_token, "ref-2");
        let config = Config {
            auth: Some(fresh),
            ..Config::default()
        };
        assert_eq!(
            header(&Kiro.headers(&env().ctx(), &config), "authorization"),
            Some("Bearer tok-2")
        );
        assert!(answer(401, r#"{"message":"Bad credentials"}"#, Some(&previous)).is_err());
    }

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

    const SIGNED_ARN: &str = "arn:aws:codewhisperer:us-east-1:111122223333:profile/ABCDEF";
    const REDIRECT: &str = "http://127.0.0.1:49153/oauth/callback";
    const ORGANIZATION: &str = "login_option=awsidc&issuer_url=https%3A%2F%2Facme.awsapps.com%2Fstart&idc_region=eu-west-1&state=r2x32";

    fn signed(replies: &[(u16, &str)], visits: &[(&str, &str)]) -> (Result<Config, String>, Env) {
        let host = replies
            .iter()
            .fold(FakeHost::default(), |host, (status, body)| {
                host.reply(*status, body)
            });
        let host = visits
            .iter()
            .fold(host, |host, (path, query)| host.visit(path, query));
        let env = Env::new(Kiro.settings(), host);
        (Kiro.sign_in(&env.ctx()), env)
    }

    fn auth_of(config: Result<Config, String>) -> Tokens {
        config
            .unwrap_or_else(|e| panic!("{e}"))
            .auth
            .unwrap_or_default()
    }

    const REGISTERED: &str = r#"{"clientId":"cid","clientSecret":"secret"}"#;

    fn organization(visit: &str) -> (Result<Config, String>, Env) {
        let tokens = r#"{"accessToken":"a","refreshToken":"r","expiresIn":900}"#;
        let profiles = format!(r#"{{"profiles":[{{"arn":"{SIGNED_ARN}","profileName":"Acme"}}]}}"#);
        signed(
            &[
                (200, REGISTERED),
                (200, tokens),
                (403, ""),
                (200, &profiles),
            ],
            &[
                ("/signin/callback", visit),
                ("/oauth/callback", "code=org-code&state=r4x32"),
            ],
        )
    }

    fn social(query: &str) -> (Result<Config, String>, Env) {
        let body =
            format!(r#"{{"accessToken":"a","refreshToken":"r","profileArn":"{SIGNED_ARN}"}}"#);
        signed(&[(200, &body)], &[("/oauth/callback", query)])
    }

    fn body_of(env: &Env, at: usize) -> Value {
        json_of(&env.host.sent.borrow()[at].body)
    }

    fn urls(env: &Env) -> Vec<String> {
        env.host
            .sent
            .borrow()
            .iter()
            .map(|s| s.url.clone())
            .collect()
    }

    fn refused(visit: &str) -> String {
        let (outcome, env) = signed(&[], &[("/signin/callback", visit)]);
        assert!(env.host.sent.borrow().is_empty());
        assert!(env.host.answered.borrow()[0].starts_with("failed"));
        outcome.err().unwrap_or_default()
    }

    #[test]
    fn the_portal_gets_the_loopback_origin_and_the_challenge() {
        let (config, env) = social("login_option=google&code=c&state=r2x32");
        assert!(config.is_ok());
        let wanted = format!(
            "https://app.kiro.dev/signin?state=r2x32&code_challenge={}&code_challenge_method=S256&redirect_uri=http%3A%2F%2Flocalhost%3A49153&redirect_from=kirocli",
            challenge("r1x64")
        );
        assert_eq!(*env.host.opened.borrow(), vec![(wanted, None)]);
    }

    #[test]
    fn the_code_is_exchanged_for_the_redirect_with_the_picked_sign_in() {
        let (config, env) = social("login_option=google&code=c&state=s");
        assert!(config.is_ok());
        assert_eq!(urls(&env)[0], TOKEN);
        assert_eq!(
            body_of(&env, 0).to_json(),
            r#"{"code":"c","code_verifier":"r1x64","redirect_uri":"http://localhost:49153/oauth/callback?login_option=google"}"#
        );
    }

    #[test]
    fn only_google_and_github_codes_go_to_kiros_auth_service() {
        let (other, _) = social("login_option=facebook&code=c");
        assert!(other.err().is_some_and(|e| e.contains("facebook")));
        assert!(social("code=c").0.is_err());
        assert!(social("login_option=github&code=c").0.is_ok());
    }

    #[test]
    fn the_portal_names_an_organizations_start_url_and_region() {
        let (config, env) = organization(ORGANIZATION);
        assert!(config.is_ok());
        assert_eq!(
            urls(&env)[0],
            "https://oidc.eu-west-1.amazonaws.com/client/register"
        );
        assert_eq!(
            body_of(&env, 0).text("issuerUrl"),
            "https://acme.awsapps.com/start"
        );
        let (_, builder) = organization("login_option=builderid&state=s");
        assert_eq!(
            urls(&builder)[0],
            "https://oidc.us-east-1.amazonaws.com/client/register"
        );
        assert_eq!(
            body_of(&builder, 0).text("issuerUrl"),
            "https://view.awsapps.com/start"
        );
    }

    #[test]
    fn an_organization_answer_without_its_start_url_or_region_says_so() {
        assert!(
            refused("login_option=awsidc&issuer_url=&amplitude_device_id=").contains("issuer_url")
        );
        assert!(
            refused("login_option=awsidc&issuer_url=https%3A%2F%2Fa.example").contains("region")
        );
        assert!(
            refused(
                "login_option=awsidc&issuer_url=https%3A%2F%2Fa.example&idc_region=evil.host%2Fx"
            )
            .contains("is not an AWS region")
        );
        assert!(
            refused("login_option=awsidc&issuer_url=http%3A%2F%2Fa.example&idc_region=us-east-1")
                .contains("not https")
        );
    }

    #[test]
    fn the_client_registers_with_the_region_and_the_browser_authorizes_there() {
        let (config, env) = organization(ORGANIZATION);
        assert!(config.is_ok());
        let registered = body_of(&env, 0);
        assert_eq!(registered.text("clientName"), "Kiro CLI");
        assert_eq!(
            registered.at("redirectUris").to_json(),
            format!("[\"{REDIRECT}\"]")
        );
        assert_eq!(
            registered.at("grantTypes").to_json(),
            r#"["authorization_code","refresh_token"]"#
        );
        let wanted = format!(
            "redirect https://oidc.eu-west-1.amazonaws.com/authorize?response_type=code&client_id=cid&redirect_uri=http%3A%2F%2F127.0.0.1%3A49153%2Foauth%2Fcallback&scopes=codewhisperer%3Acompletions+codewhisperer%3Aanalysis+codewhisperer%3Aconversations&state=r4x32&code_challenge={}&code_challenge_method=S256",
            challenge("r3x64")
        );
        assert_eq!(env.host.answered.borrow()[0], wanted);
        let (unregistered, env) = signed(&[(400, "{}")], &[("/signin/callback", ORGANIZATION)]);
        assert!(unregistered.is_err());
        assert!(env.host.answered.borrow()[0].starts_with("failed"));
    }

    #[test]
    fn the_code_and_later_the_refresh_token_go_to_the_regions_token_endpoint() {
        let (config, env) = organization(ORGANIZATION);
        let fresh = auth_of(config);
        assert_eq!(urls(&env)[1], "https://oidc.eu-west-1.amazonaws.com/token");
        assert_eq!(
            body_of(&env, 1).to_json(),
            format!(
                r#"{{"clientId":"cid","clientSecret":"secret","grantType":"authorization_code","code":"org-code","redirectUri":"{REDIRECT}","codeVerifier":"r3x64"}}"#
            )
        );
        assert_eq!(
            (fresh.access_token.as_str(), fresh.refresh_token.as_str()),
            ("a", "r")
        );
        assert_eq!(fresh.expires_at.as_deref(), Some("1970-01-01T00:15:00Z"));
        assert_eq!(
            fresh.client.as_ref().map(Value::to_json).as_deref(),
            Some(r#"{"region":"eu-west-1","client_id":"cid","client_secret":"secret"}"#)
        );
        let refresh = Kiro
            .refresh(&env.ctx(), &fresh)
            .unwrap_or_else(|| panic!("no form"));
        assert_eq!(refresh.url, "https://oidc.eu-west-1.amazonaws.com/token");
        let asked = json_of(&refresh.body);
        assert_eq!(
            (asked.text("grantType"), asked.text("refreshToken")),
            ("refresh_token", "r")
        );
        let renewed = answer(200, r#"{"accessToken":"b"}"#, Some(&fresh)).unwrap_or_default();
        assert_eq!(
            (renewed.refresh_token.as_str(), renewed.account_id.as_str()),
            ("r", SIGNED_ARN)
        );
        assert!(renewed.client.is_some());
        assert!(answer(400, "{}", Some(&fresh)).is_err());
    }

    #[test]
    fn the_profile_comes_from_the_first_listed() {
        let (config, env) = organization(ORGANIZATION);
        assert_eq!(auth_of(config).account_id, SIGNED_ARN);
        assert_eq!(
            urls(&env)[2..4],
            [
                "https://q.us-east-1.amazonaws.com/",
                "https://q.eu-central-1.amazonaws.com/"
            ]
        );
        let asked = env.host.sent.borrow()[3].headers.clone();
        assert_eq!(header(&asked, "x-amz-target"), Some(super::PROFILES));
        assert_eq!(header(&asked, "authorization"), Some("Bearer a"));
        let (empty, _) = signed(
            &[
                (200, REGISTERED),
                (200, r#"{"accessToken":"a","refreshToken":"r"}"#),
                (200, r#"{"profiles":[]}"#),
                (403, ""),
            ],
            &[
                ("/signin/callback", ORGANIZATION),
                ("/oauth/callback", "code=c&state=r4x32"),
            ],
        );
        assert!(empty.err().is_some_and(|e| e.contains("no Kiro profile")));
    }

    #[test]
    fn an_organization_sign_in_goes_on_to_its_identity_center_in_the_same_tab() {
        let (config, env) = organization(ORGANIZATION);
        let tokens = auth_of(config);
        assert_eq!(
            (tokens.access_token.as_str(), tokens.account_id.as_str()),
            ("a", SIGNED_ARN)
        );
        assert!(tokens.client.is_some());
        assert!(
            env.host.opened.borrow()[0]
                .0
                .starts_with("https://app.kiro.dev/signin?")
        );
        let answered = env.host.answered.borrow();
        assert!(
            answered[0].starts_with("redirect https://oidc.eu-west-1.amazonaws.com/authorize?")
        );
        assert_eq!(answered[1], "done");
        assert_eq!(
            urls(&env),
            [
                "https://oidc.eu-west-1.amazonaws.com/client/register",
                "https://oidc.eu-west-1.amazonaws.com/token",
                "https://q.us-east-1.amazonaws.com/",
                "https://q.eu-central-1.amazonaws.com/",
                "https://q.us-east-1.amazonaws.com/",
            ]
        );
        assert!(
            env.host.sent.borrow()[1]
                .body
                .contains(r#""code":"org-code""#)
        );
    }

    #[test]
    fn an_account_without_a_profile_is_told_so() {
        let (outcome, _) = signed(
            &[
                (200, REGISTERED),
                (200, r#"{"accessToken":"a","refreshToken":"r"}"#),
                (403, ""),
                (200, r#"{"profiles":[]}"#),
            ],
            &[
                ("/signin/callback", "login_option=builderid&state=r2x32"),
                ("/oauth/callback", "code=c&state=r4x32"),
            ],
        );
        assert!(outcome.err().is_some_and(|e| e.contains("no Kiro profile")));
    }

    fn answered(info: (u16, &str)) -> (Tokens, Env) {
        let body =
            format!(r#"{{"accessToken":"a","refreshToken":"r","profileArn":"{SIGNED_ARN}"}}"#);
        let (config, env) = signed(
            &[(200, &body), info],
            &[("/oauth/callback", "login_option=google&code=c&state=r2x32")],
        );
        (auth_of(config), env)
    }

    #[test]
    fn the_account_is_shown_by_its_email_which_a_refresh_keeps() {
        let (tokens, env) = answered((
            200,
            r#"{"userInfo":{"email":"ana@example.com","userId":"u"}}"#,
        ));
        assert_eq!(tokens.email.as_deref(), Some("ana@example.com"));
        let asked = env.host.sent.borrow()[1].clone();
        assert_eq!(asked.url, "https://q.us-east-1.amazonaws.com/");
        assert_eq!(
            header(&asked.headers, "x-amz-target"),
            Some("AmazonCodeWhispererService.GetUsageLimits")
        );
        assert_eq!(
            json_of(&asked.body).to_json(),
            format!(
                r#"{{"origin":"KIRO_CLI","profileArn":"{SIGNED_ARN}","isEmailRequired":true}}"#
            )
        );
        let renewed = answer(200, r#"{"accessToken":"b"}"#, Some(&tokens)).unwrap_or_default();
        assert_eq!(renewed.email.as_deref(), Some("ana@example.com"));
        assert_eq!(renewed.account_id, SIGNED_ARN);
        for auth in [tokens, renewed] {
            let config = Config {
                auth: Some(auth),
                ..Config::default()
            };
            assert_eq!(Kiro.account_key(&config).as_deref(), Some("u"));
        }
    }

    #[test]
    fn two_people_on_the_shared_profile_are_told_apart_without_an_email() {
        let key = |info: (u16, &str)| {
            let config = Config {
                auth: Some(answered(info).0),
                ..Config::default()
            };
            Kiro.account_key(&config)
        };
        let found: Vec<Option<String>> = ["u-1", "u-2"]
            .iter()
            .map(|id| key((200, &format!(r#"{{"userInfo":{{"userId":"{id}"}}}}"#))))
            .collect();
        assert_eq!(
            found,
            vec![Some("u-1".to_string()), Some("u-2".to_string())]
        );
        assert_eq!([key((403, "")), key((200, "{}"))], [None, None]);
    }

    #[test]
    fn without_an_email_the_account_is_kept_by_its_profile_and_shown_by_the_short_name() {
        for info in [
            (403, ""),
            (200, "{}"),
            (200, r#"{"userInfo":{"email":"none"}}"#),
            (200, "not json"),
        ] {
            let (tokens, _) = answered(info);
            assert_eq!(tokens.email, None);
            assert_eq!(tokens.account_id, SIGNED_ARN);
        }
        assert_eq!(auth_of(organization(ORGANIZATION).0).email, None);
        assert_eq!(Kiro.account_name(SIGNED_ARN), "profile/ABCDEF");
        for kept in ["ana@example.com", "arn:short", ""] {
            assert_eq!(Kiro.account_name(kept), kept);
        }
    }
}
