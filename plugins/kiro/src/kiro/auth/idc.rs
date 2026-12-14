use crate::kiro::encode::region_name;
use builtin::ai_providers::jv::{Jv, parse};
use builtin::ai_providers::support::oauth::{form, json_request, later, query_value};
use builtin::ai_providers::support::{integer, regional, text_field};
use builtin::obj;
use json::Value;
use sdk::{Ctx, Form, TokenAnswer, Tokens};

const LIFETIME: u64 = 3600;
const GLIMPSE: usize = 160;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    pub region: String,
    pub client_id: String,
    pub client_secret: String,
}

impl Client {
    pub fn value(&self) -> Value {
        obj! {
            "region" => self.region.as_str(),
            "client_id" => self.client_id.as_str(),
            "client_secret" => self.client_secret.as_str(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Portal {
    Social,
    Organization { start_url: String, region: String },
}

fn aws_region(text: &str) -> bool {
    text.len() <= 32 && text.contains('-') && region_name(text)
}

const CENTERS: [&str; 4] = [
    ".awsapps.com",
    ".awsapps.cn",
    ".app.aws",
    ".identitycenter.amazonaws.com",
];

pub fn identity_center(start_url: &str) -> bool {
    let rest = start_url.strip_prefix("https://").unwrap_or_default();
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let label = |label: &str| {
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        !label.is_empty() && label.bytes().all(plain)
    };
    let dotted = format!(".{host}");
    let known = CENTERS.iter().any(|center| dotted.ends_with(center));
    let plain = !start_url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace());
    known && plain && host.split('.').all(label) && host.split('.').count() >= 3
}

pub fn portal_answer(ctx: &Ctx, path: &str, query: &str) -> Result<Portal, String> {
    let value = |name: &str| {
        query_value(query, name)
            .map(|found| found.trim().to_string())
            .filter(|found| !found.is_empty())
    };
    let option = value("login_option").unwrap_or_default().to_lowercase();
    if (option == "google" || option == "github") && path == ctx.settings.get("callback_path") {
        return Ok(Portal::Social);
    }
    if option == "awsidc" || option == "builderid" {
        let builder = option == "builderid";
        let start_url = value("issuer_url")
            .or_else(|| builder.then(|| ctx.settings.get("builder_id_url").to_string()));
        let region = value("idc_region")
            .or_else(|| value("sso_region"))
            .or_else(|| builder.then(|| "us-east-1".to_string()));
        let start_url = start_url.ok_or(
            "Kiro's portal did not say which organization to sign in to (no issuer_url); check the start URL on the \"Your organization\" option and try again",
        )?;
        if !start_url.starts_with("https://") {
            return Err(format!(
                "the organization's start URL is not https: {start_url}"
            ));
        }
        if !identity_center(&start_url) {
            return Err(format!(
                "{start_url} is not an AWS IAM Identity Center start URL such as https://<name>.awsapps.com/start, so the sign-in stopped before reaching it; check the start URL on the \"Your organization\" option and try again"
            ));
        }
        let region = region.ok_or(
            "Kiro's portal did not say the organization's AWS region (no idc_region); try again",
        )?;
        if !aws_region(&region) {
            return Err(format!("`{region}` is not an AWS region"));
        }
        return Ok(Portal::Organization { start_url, region });
    }
    if option.is_empty() {
        return Err("Kiro's sign-in did not say how you signed in; try again".to_string());
    }
    Err(format!(
        "signing in to Kiro with {option} is not supported yet"
    ))
}

fn oidc(ctx: &Ctx, region: &str) -> String {
    regional(ctx.settings.get("oidc_url"), region)
}

pub fn register(ctx: &Ctx, region: &str, start_url: &str, redirect: &str) -> Form {
    let words = |key: &str| {
        Value::Array(
            ctx.settings
                .words(key)
                .into_iter()
                .map(Value::String)
                .collect(),
        )
    };
    json_request(
        &format!("{}/client/register", oidc(ctx, region)),
        obj! {
            "clientName" => ctx.settings.get("client_name"),
            "clientType" => "public",
            "scopes" => words("scopes"),
            "grantTypes" => Value::Array(vec![
                Value::String("authorization_code".to_string()),
                Value::String("refresh_token".to_string()),
            ]),
            "redirectUris" => Value::Array(vec![Value::String(redirect.to_string())]),
            "issuerUrl" => start_url,
        },
    )
}

fn glimpse(body: &str) -> String {
    let flat: String = body
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(GLIMPSE)
        .collect();
    match flat.trim() {
        "" => "an empty answer".to_string(),
        shown if body.chars().count() > GLIMPSE => format!("{shown}…"),
        shown => shown.to_string(),
    }
}

pub fn registered(region: &str, status: u16, body: &str) -> Result<Client, String> {
    if status != 200 {
        return Err(format!(
            "the organization's sign-in service returned HTTP {status}; try again"
        ));
    }
    let value = parse(body).ok_or_else(|| {
        format!(
            "the organization's sign-in service answered with something that is not JSON ({}); check the network or a proxy in between and try again",
            glimpse(body)
        )
    })?;
    match (
        text_field(&value, "clientId"),
        text_field(&value, "clientSecret"),
    ) {
        (Some(client_id), Some(client_secret)) => Ok(Client {
            region: region.to_string(),
            client_id,
            client_secret,
        }),
        _ => Err("the organization's sign-in service registered no client; try again".to_string()),
    }
}

pub fn authorize(
    ctx: &Ctx,
    client: &Client,
    redirect: &str,
    state: &str,
    challenge: &str,
) -> String {
    let query = form(&[
        ("response_type", "code"),
        ("client_id", &client.client_id),
        ("redirect_uri", redirect),
        ("scopes", ctx.settings.get("scopes")),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
    ]);
    format!("{}/authorize?{query}", oidc(ctx, &client.region))
}

pub fn exchange(ctx: &Ctx, client: &Client, code: &str, verifier: &str, redirect: &str) -> Form {
    json_request(
        &format!("{}/token", oidc(ctx, &client.region)),
        obj! {
            "clientId" => client.client_id.as_str(),
            "clientSecret" => client.client_secret.as_str(),
            "grantType" => "authorization_code",
            "code" => code,
            "redirectUri" => redirect,
            "codeVerifier" => verifier,
        },
    )
}

pub fn refresh(ctx: &Ctx, client: &Client, previous: &Tokens) -> Form {
    json_request(
        &format!("{}/token", oidc(ctx, &client.region)),
        obj! {
            "clientId" => client.client_id.as_str(),
            "clientSecret" => client.client_secret.as_str(),
            "grantType" => "refresh_token",
            "refreshToken" => previous.refresh_token.as_str(),
        },
    )
}

pub fn tokens(client: &Client, answer: &TokenAnswer) -> Result<Tokens, String> {
    if answer.status != 200 {
        return Err(format!(
            "the organization's sign-in service returned HTTP {}; sign in again",
            answer.status
        ));
    }
    let value = parse(answer.body).ok_or("invalid token response; sign in again")?;
    let access = text_field(&value, "accessToken").ok_or("the sign-in returned no access token")?;
    let refresh = text_field(&value, "refreshToken")
        .or_else(|| {
            answer
                .previous
                .map(|previous| previous.refresh_token.trim().to_string())
                .filter(|text| !text.is_empty())
        })
        .ok_or("the sign-in returned no refresh token; sign in again")?;
    let lifetime = integer(&value, "expiresIn")
        .filter(|seconds| *seconds > 0)
        .unwrap_or(LIFETIME);
    Ok(Tokens {
        access_token: access,
        refresh_token: refresh,
        account_id: answer
            .previous
            .map(|previous| previous.account_id.clone())
            .unwrap_or_default(),
        expires_at: later(answer.now_ms, lifetime as i64),
        email: answer.previous.and_then(|previous| previous.email.clone()),
        subject: answer
            .previous
            .and_then(|previous| previous.subject.clone()),
        client: Some(client.value()),
    })
}

pub fn client_of(tokens: &Tokens) -> Option<Client> {
    let client = tokens.client.as_ref()?;
    let field = |key: &str| client.at(key).as_str().map(str::to_string);
    Some(Client {
        region: field("region")?,
        client_id: field("client_id")?,
        client_secret: field("client_secret")?,
    })
}

pub fn first_profile(status: u16, body: &str) -> Option<String> {
    if status != 200 {
        return None;
    }
    let value = parse(body)?;
    value
        .list("profiles")
        .iter()
        .find_map(|profile| profile.at("arn").as_str().map(str::to_string))
}
