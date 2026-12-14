use builtin::ai_providers::jv::parse;
use builtin::ai_providers::support::oauth::{form, json_request, later, query_value};
use builtin::ai_providers::support::{integer, text_field};
use builtin::obj;
use sdk::{Ctx, Form, TokenAnswer, Tokens};

const LIFETIME: u64 = 3600;

pub fn portal(
    ctx: &Ctx,
    challenge: &str,
    state: &str,
    redirect: &str,
    pinned: Option<&(String, String)>,
) -> String {
    let path = ctx.settings.get("callback_path");
    let origin = redirect.strip_suffix(path).unwrap_or(redirect);
    let mut fields = vec![
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("redirect_uri", origin),
        ("redirect_from", "kirocli"),
    ];
    if let Some((start_url, region)) = pinned {
        fields.push(("idc_start_url", start_url));
        fields.push(("idc_region", region));
    }
    format!("{}?{}", ctx.settings.get("portal_url"), form(&fields))
}

pub fn redirect(callback: &str, query: &str) -> Result<String, String> {
    let option = query_value(query, "login_option").unwrap_or_default();
    match option.as_str() {
        "google" | "github" => Ok(format!(
            "{callback}?{}",
            form(&[("login_option", option.as_str())])
        )),
        "" => Err("Kiro's sign-in did not say how you signed in; try again".to_string()),
        other => Err(format!(
            "signing in to Kiro with {other} is not supported yet; sign in with Google or GitHub"
        )),
    }
}

pub fn exchange(ctx: &Ctx, code: &str, verifier: &str, redirect_uri: &str) -> Form {
    json_request(
        ctx.settings.get("token_url"),
        obj! { "code" => code, "code_verifier" => verifier, "redirect_uri" => redirect_uri },
    )
}

pub fn refresh(ctx: &Ctx, previous: &Tokens) -> Form {
    json_request(
        ctx.settings.get("refresh_url"),
        obj! { "refreshToken" => previous.refresh_token.as_str() },
    )
}

pub fn tokens(answer: &TokenAnswer) -> Result<Tokens, String> {
    if answer.status != 200 {
        return Err(format!(
            "Kiro's auth service returned HTTP {}; sign in again",
            answer.status
        ));
    }
    let value = parse(answer.body).ok_or("invalid Kiro token response; sign in again")?;
    let kept = |pick: fn(&Tokens) -> &str| {
        answer
            .previous
            .map(pick)
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
    };
    let access = text_field(&value, "accessToken").ok_or("Kiro returned no access token")?;
    let refresh = text_field(&value, "refreshToken")
        .or_else(|| kept(|previous| &previous.refresh_token))
        .ok_or("Kiro returned no refresh token; sign in again")?;
    let account = text_field(&value, "profileArn")
        .or_else(|| kept(|previous| &previous.account_id))
        .ok_or("Kiro returned no profile ARN; sign in again")?;
    let lifetime = integer(&value, "expiresIn")
        .filter(|seconds| *seconds > 0)
        .unwrap_or(LIFETIME);
    Ok(Tokens {
        access_token: access,
        refresh_token: refresh,
        account_id: account,
        expires_at: later(answer.now_ms, lifetime as i64),
        email: answer.previous.and_then(|previous| previous.email.clone()),
        subject: answer
            .previous
            .and_then(|previous| previous.subject.clone()),
        client: None,
    })
}
