use super::Antigravity;
use super::encode::user_agent;
use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::support::flow::{self, Browser};
use crate::ai_providers::support::oauth::{self, Reply, form, form_request};
use crate::ai_providers::support::{bearer, email, pair, text_field, text_value};
use crate::obj;
use json::Value;
use sdk::{Config, Ctx, Form, Session, TokenAnswer, Tokens};

const FREE_TIER: &str = "free-tier";

const ONBOARD_ATTEMPTS: u32 = 10;
const ONBOARD_WAIT: u64 = 5;

fn project_of(value: &Value) -> Option<String> {
    let project = value.at("cloudaicompanionProject");
    text_value(project).or_else(|| text_field(project, "id"))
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
        email(parse(&reached.body)?.text("email"))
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

pub fn sign_in(ctx: &Ctx) -> Result<Config, String> {
    let authorize = |challenge: &str, state: &str, redirect: &str| {
        Antigravity.authorize(ctx, challenge, state, redirect)
    };
    let exchange = |code: &str, _state: &str, verifier: &str, redirect: &str| {
        Antigravity.token_form(
            ctx,
            &[
                ("code", code),
                ("grant_type", "authorization_code"),
                ("redirect_uri", redirect),
                ("code_verifier", verifier),
            ],
        )
    };
    let tokens = |answer: &TokenAnswer| Antigravity.tokens(ctx, answer);
    let flow = Browser {
        state_bytes: 32,
        authorize: &authorize,
        exchange: &exchange,
        tokens: &tokens,
    };
    let mut auth = flow::browser(ctx, &flow)?;
    auth.account_id = Antigravity.project(ctx, &auth.access_token);
    if auth.email.is_none() {
        auth.email = Antigravity.email(ctx, &auth.access_token);
    }
    Ok(Config {
        auth: Some(auth),
        ..Config::default()
    })
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::antigravity::Antigravity;
    use crate::ai_providers::antigravity::testing::{SECRET, env, env_with};
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::support::host::{Env, FakeHost};
    use crate::ai_providers::support::oauth::challenge;
    use json::Value;
    use sdk::{Config, Provider, Session, TokenAnswer, Tokens};

    const CLIENT: &str =
        "1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com";
    const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
    const TOKEN: &str = "https://oauth2.googleapis.com/token";
    const USERINFO: &str = "https://www.googleapis.com/oauth2/v1/userinfo?alt=json";
    const LOAD: &str = "https://daily-cloudcode-pa.googleapis.com/v1internal:loadCodeAssist";
    const ONBOARD: &str = "https://daily-cloudcode-pa.googleapis.com/v1internal:onboardUser";
    const TOKENS: &str = r#"{"access_token":"a","refresh_token":"r","expires_in":3599}"#;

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
}
