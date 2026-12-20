use super::{discovered, safe, same_origin};
use crate::tools::connector::grant::{self, Grant};
use crate::tools::connector::mcp::union;
use json::Value;
use providers::support::oauth::{component, form};
use sdk::ports::Http;

const CLIENT_ASSERTION: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";
const TOKEN_EXCHANGE: &str = "urn:ietf:params:oauth:grant-type:token-exchange";
const ID_JAG: &str = "urn:ietf:params:oauth:token-type:id-jag";
const ID_TOKEN: &str = "urn:ietf:params:oauth:token-type:id_token";
const JWT_BEARER: &str = "urn:ietf:params:oauth:grant-type:jwt-bearer";

#[derive(Clone, PartialEq, Eq, Default)]
pub struct Credentials {
    pub client_id: String,
    pub client_secret: String,
    pub assertion: String,
    pub scope: String,
    pub token_url: String,
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct Enterprise {
    pub id_token: String,
    pub idp_token_url: String,
    pub idp_client_id: String,
    pub idp_client_secret: String,
    pub client_id: String,
    pub client_secret: String,
    pub scope: String,
    pub token_url: String,
    pub issuer: String,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Machine {
    Credentials(Credentials),
    Enterprise(Enterprise),
}

impl std::fmt::Debug for Machine {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Machine")
    }
}

struct Client<'a> {
    id: &'a str,
    secret: &'a str,
}

fn scopes(configured: &str, wanted: &str) -> String {
    let split =
        |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    union(&split(configured), &split(wanted)).join(" ")
}

fn posted<'a>(
    http: &dyn Http,
    url: &str,
    mut pairs: Vec<(&'a str, &'a str)>,
    client: &Client<'a>,
) -> Result<String, String> {
    let mut headers = vec![
        (
            "Content-Type".to_string(),
            "application/x-www-form-urlencoded".to_string(),
        ),
        ("Accept".to_string(), "application/json".to_string()),
    ];
    match (client.id.is_empty(), client.secret.is_empty()) {
        (false, false) => {
            let pair = format!("{}:{}", component(client.id), component(client.secret));
            let basic = encoding::base64::encode(pair.as_bytes());
            headers.push(("Authorization".to_string(), format!("Basic {basic}")));
        }
        (false, true) => pairs.push(("client_id", client.id)),
        _ => {}
    }
    let pairs: Vec<(&str, &str)> = pairs
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .collect();
    Ok(http.post(url, &headers, &form(&pairs))?.body)
}

fn located(
    http: &dyn Http,
    resource: &str,
    (token, issuer): (&str, &str),
) -> Result<(String, String), String> {
    let mut found = (token.to_string(), issuer.to_string());
    let pinned = match issuer {
        "" | "-" => resource,
        named => named,
    };
    if found.0.is_empty() || found.1.is_empty() {
        let server = discovered(http, resource).ok_or_else(|| {
            format!("{resource} does not describe its OAuth server; set token_url in the connector")
        })?;
        if found.0.is_empty() && !same_origin(&server.token, pinned) {
            return Err(format!(
                "{resource} names its token address at {}, not at {pinned}; set token_url in the connector if that server is the one to trust with its credentials",
                server.token
            ));
        }
        if found.0.is_empty() {
            found.0 = server.token;
        }
        if found.1.is_empty() {
            found.1 = server.issuer;
        }
    }
    match safe(&found.0) {
        true => Ok(found),
        false => Err(format!(
            "the token address of {resource} is not https; it is not safe to sign in"
        )),
    }
}

fn credentials(
    http: &dyn Http,
    resource: &str,
    held: &Credentials,
    scope: &str,
) -> Result<(String, String), String> {
    let (token, _) = located(http, resource, (&held.token_url, "-"))?;
    let mut pairs = vec![
        ("grant_type", "client_credentials"),
        ("resource", resource),
        ("scope", scope),
    ];
    if !held.assertion.is_empty() {
        pairs.push(("client_assertion_type", CLIENT_ASSERTION));
        pairs.push(("client_assertion", held.assertion.as_str()));
    }
    let client = Client {
        id: &held.client_id,
        secret: &held.client_secret,
    };
    Ok((posted(http, &token, pairs, &client)?, token))
}

fn vouched(
    http: &dyn Http,
    resource: &str,
    held: &Enterprise,
    (issuer, scope): (&str, &str),
) -> Result<String, String> {
    let pairs = vec![
        ("grant_type", TOKEN_EXCHANGE),
        ("requested_token_type", ID_JAG),
        ("audience", issuer),
        ("resource", resource),
        ("scope", scope),
        ("subject_token", held.id_token.as_str()),
        ("subject_token_type", ID_TOKEN),
    ];
    let client = Client {
        id: &held.idp_client_id,
        secret: &held.idp_client_secret,
    };
    let body = posted(http, &held.idp_token_url, pairs, &client)?;
    let answer = json::parse(&body).unwrap_or(Value::Null);
    let text = |key: &str| answer.get(key).and_then(Value::as_str).unwrap_or("");
    let kind = text("issued_token_type");
    if text("access_token").is_empty() || !(kind.is_empty() || kind == ID_JAG) {
        let why = [
            text("error_description"),
            text("error"),
            "no grant came back",
        ];
        let why = why
            .into_iter()
            .find(|said| !said.is_empty())
            .unwrap_or_default();
        return Err(format!(
            "the identity provider refused to vouch for this program ({why}); sign in to it again to get a fresh ID token"
        ));
    }
    Ok(text("access_token").to_string())
}

fn enterprise(
    http: &dyn Http,
    resource: &str,
    held: &Enterprise,
    scope: &str,
) -> Result<(String, String), String> {
    if !safe(&held.idp_token_url) {
        return Err(
            "the identity provider's token address is not https; it is not safe to sign in"
                .to_string(),
        );
    }
    let (token, issuer) = located(http, resource, (&held.token_url, &held.issuer))?;
    let grant = vouched(http, resource, held, (&issuer, scope))?;
    let pairs = vec![
        ("grant_type", JWT_BEARER),
        ("assertion", grant.as_str()),
        ("resource", resource),
        ("scope", scope),
    ];
    let client = Client {
        id: &held.client_id,
        secret: &held.client_secret,
    };
    Ok((posted(http, &token, pairs, &client)?, token))
}

pub fn issued(
    http: &dyn Http,
    machine: &Machine,
    resource: &str,
    held: &Grant,
    now_ms: i64,
) -> Result<Grant, String> {
    let (configured, client_id) = match machine {
        Machine::Credentials(found) => (&found.scope, &found.client_id),
        Machine::Enterprise(found) => (&found.scope, &found.client_id),
    };
    let scope = scopes(configured, &held.scope);
    let (body, token_url) = match machine {
        Machine::Credentials(found) => credentials(http, resource, found, &scope)?,
        Machine::Enterprise(found) => enterprise(http, resource, found, &scope)?,
    };
    let previous = Grant {
        token_url,
        client_id: client_id.clone(),
        scope: held.scope.clone(),
        ..Grant::default()
    };
    grant::tokens(&body, now_ms, &previous)
}

#[cfg(test)]
mod tests;
