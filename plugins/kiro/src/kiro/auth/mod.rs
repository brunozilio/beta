mod idc;
mod social;

use super::Kiro;
use builtin::ai_providers::support::flow::post;
use builtin::ai_providers::support::oauth::challenge;
use builtin::ai_providers::support::regional;
use idc::{Client, Portal};
use sdk::ports::Listening;
use sdk::{Ctx, Form, Session, TokenAnswer, Tokens};

const PORTAL_CALLBACK: &str = "/signin/callback";

fn profile(ctx: &Ctx, access: &str) -> Result<String, String> {
    let agent = ctx.settings.get("user_agent_runtime");
    for region in ctx.settings.words("profile_regions") {
        let headers = vec![
            builtin::ai_providers::support::bearer(access),
            builtin::ai_providers::support::pair("content-type", "application/x-amz-json-1.0"),
            builtin::ai_providers::support::pair("x-amz-target", crate::kiro::PROFILES),
            builtin::ai_providers::support::pair("user-agent", agent),
            builtin::ai_providers::support::pair("x-amz-user-agent", agent),
        ];
        let url = regional(ctx.settings.get("q_url"), &region);
        let Ok(reached) = ctx.http.post(&url, &headers, r#"{"maxResults":10}"#) else {
            continue;
        };
        if let Some(arn) = idc::first_profile(reached.status, &reached.body) {
            return Ok(arn);
        }
    }
    Err("signed in, but this account has no Kiro profile; ask your organization's administrator to add you to one".to_string())
}

fn organization(
    ctx: &Ctx,
    client: &Client,
    code: &str,
    verifier: &str,
    redirect: &str,
) -> Result<Tokens, String> {
    let reached = post(ctx, &idc::exchange(ctx, client, code, verifier, redirect))?;
    let mut tokens = idc::tokens(
        client,
        &TokenAnswer {
            status: reached.status,
            body: &reached.body,
            previous: None,
            now_ms: ctx.clock.now_ms(),
        },
    )?;
    tokens.account_id = profile(ctx, &tokens.access_token)?;
    Ok(tokens)
}

fn social(
    ctx: &Ctx,
    answer: usize,
    query: &str,
    listened: &Listening,
    verifier: &str,
) -> Result<Tokens, String> {
    let code = match ctx.callback.code(answer) {
        Ok(code) => {
            ctx.callback.finish(answer, None)?;
            code
        }
        Err(error) => {
            ctx.callback.finish(answer, Some(&error))?;
            return Err(error);
        }
    };
    let back = social::redirect(&listened.redirect, query)?;
    let reached = post(ctx, &social::exchange(ctx, &code, verifier, &back))?;
    social::tokens(&TokenAnswer {
        status: reached.status,
        body: &reached.body,
        previous: None,
        now_ms: ctx.clock.now_ms(),
    })
}

fn failing<T>(ctx: &Ctx, answer: usize, result: Result<T, String>) -> Result<T, String> {
    if let Err(error) = &result {
        ctx.callback.finish(answer, Some(error))?;
    }
    result
}

fn organization_sign_in(
    ctx: &Ctx,
    answer: usize,
    listened: &Listening,
    start_url: &str,
    region: &str,
) -> Result<Tokens, String> {
    let redirect = ctx
        .settings
        .get("organization_redirect")
        .replace("{port}", &listened.port.to_string());
    let client = failing(
        ctx,
        answer,
        (|| {
            let reached = post(ctx, &idc::register(ctx, region, start_url, &redirect))?;
            idc::registered(region, reached.status, &reached.body)
        })(),
    )?;
    let verifier = ctx.random.token(64);
    let state = ctx.random.token(32);
    let to = idc::authorize(ctx, &client, &redirect, &state, &challenge(&verifier));
    ctx.callback.redirect(answer, &to)?;
    let back = ctx.callback.next(listened.listener, &state, &[])?.answer;
    let signed = (|| {
        let code = ctx.callback.code(back)?;
        organization(ctx, &client, &code, &verifier, &redirect)
    })();
    let tokens = failing(ctx, back, signed)?;
    ctx.callback.finish(back, None)?;
    Ok(tokens)
}

pub fn sign_in(ctx: &Ctx) -> Result<Tokens, String> {
    let port = builtin::ai_providers::support::flow::callback_port(ctx)?;
    let listened = ctx
        .callback
        .listen(port, ctx.settings.get("callback_path"))?;
    let verifier = ctx.random.token(64);
    let state = ctx.random.token(32);
    let url = social::portal(ctx, &challenge(&verifier), &state, &listened.redirect);
    ctx.browser.open(&url, None)?;
    let arrived = ctx
        .callback
        .next(listened.listener, &state, &[PORTAL_CALLBACK])?;
    let found = failing(
        ctx,
        arrived.answer,
        idc::portal_answer(ctx, &arrived.path, &arrived.query),
    )?;
    match found {
        Portal::Social => social(ctx, arrived.answer, &arrived.query, &listened, &verifier),
        Portal::Organization { start_url, region } => {
            organization_sign_in(ctx, arrived.answer, &listened, &start_url, &region)
        }
    }
}

impl Session for Kiro {
    fn retries_after_refresh(&self, status: u16) -> bool {
        status == 401 || status == 403
    }

    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        Some(match idc::client_of(previous) {
            Some(client) => idc::refresh(ctx, &client, previous),
            None => social::refresh(ctx, previous),
        })
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        match answer.previous.and_then(idc::client_of) {
            Some(client) => idc::tokens(&client, answer),
            None => social::tokens(answer),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::kiro::Kiro;
    use crate::kiro::testing::{
        ARN, EAST, ORGANIZATION, REGISTERED, SIGNED_ARN, answer, auth_of, env, json_of,
        organization, signed, signed_in,
    };
    use builtin::ai_providers::jv::Jv;
    use builtin::ai_providers::support::host::{Env, encode, header, turn_of};
    use builtin::ai_providers::support::oauth::challenge;
    use json::Value;
    use sdk::{Config, Provider, Session, Tokens};

    const REFRESH: &str = "https://prod.us-east-1.auth.desktop.kiro.dev/refreshToken";
    const TOKEN: &str = "https://prod.us-east-1.auth.desktop.kiro.dev/oauth/token";

    const REDIRECT: &str = "http://127.0.0.1:49153/oauth/callback";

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
    fn a_registration_answer_that_is_not_json_is_shown_in_the_error() {
        let page = "<html>\n<title>Blocked</title></html>";
        let (outcome, _) = signed(&[(200, page)], &[("/signin/callback", ORGANIZATION)]);
        let error = outcome.err().unwrap_or_default();
        assert!(
            error.contains("not JSON (<html> <title>Blocked</title></html>)"),
            "{error}"
        );
        let (empty, _) = signed(&[(200, "")], &[("/signin/callback", ORGANIZATION)]);
        assert!(
            empty
                .err()
                .unwrap_or_default()
                .contains("(an empty answer)")
        );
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
        assert_eq!(header(&asked, "x-amz-target"), Some(crate::kiro::PROFILES));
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
}
