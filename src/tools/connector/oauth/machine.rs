use super::{discovered, safe};
use crate::ai_providers::support::oauth::{component, form};
use crate::tools::connector::grant::{self, Grant};
use crate::tools::connector::mcp::union;
use json::Value;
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
    if found.0.is_empty() || found.1.is_empty() {
        let server = discovered(http, resource).ok_or_else(|| {
            format!("{resource} does not describe its OAuth server; set token_url in the connector")
        })?;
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
mod tests {
    use super::*;
    use testkit::ScriptedHttp;

    const TOKEN: &str = r#"{"access_token":"m2m","expires_in":600}"#;

    fn sent(http: &ScriptedHttp, at: usize) -> (String, Vec<(String, String)>, String) {
        http.calls.lock().unwrap()[at].clone()
    }

    #[test]
    fn client_credentials_with_a_secret_go_in_basic_and_ask_for_the_resource_and_scopes() {
        let http = ScriptedHttp::default();
        http.says(200, TOKEN, &[]);
        let machine = Machine::Credentials(Credentials {
            client_id: "svc".to_string(),
            client_secret: "s:3".to_string(),
            scope: "read".to_string(),
            token_url: "https://as.test/token".to_string(),
            ..Credentials::default()
        });
        let held = Grant {
            scope: "write".to_string(),
            ..Grant::default()
        };
        let grant = issued(&http, &machine, "https://mcp.test/mcp", &held, 1_000).unwrap();
        assert_eq!((grant.access.as_str(), grant.expires_ms), ("m2m", 601_000));
        assert_eq!(grant.scope, "write");
        let (url, headers, body) = sent(&http, 0);
        assert_eq!(url, "https://as.test/token");
        let basic = encoding::base64::encode(b"svc:s%3A3");
        assert!(headers.contains(&("Authorization".into(), format!("Basic {basic}"))));
        assert_eq!(
            body,
            "grant_type=client_credentials&resource=https%3A%2F%2Fmcp.test%2Fmcp&scope=read+write"
        );
    }

    #[test]
    fn a_signed_assertion_is_sent_instead_of_a_secret_and_the_token_address_is_discovered() {
        let http = ScriptedHttp::default();
        http.says(404, "", &[]);
        http.says(404, "", &[]);
        http.says(404, "", &[]);
        http.says(
            200,
            r#"{"issuer":"https://mcp.test","token_endpoint":"https://mcp.test/token"}"#,
            &[],
        );
        http.says(200, TOKEN, &[]);
        let machine = Machine::Credentials(Credentials {
            client_id: "svc".to_string(),
            assertion: "eyJ.jwt.sig".to_string(),
            ..Credentials::default()
        });
        issued(
            &http,
            &machine,
            "https://mcp.test/mcp",
            &Grant::default(),
            0,
        )
        .unwrap();
        let (url, headers, body) = sent(&http, 4);
        assert_eq!(url, "https://mcp.test/token");
        assert!(!headers.iter().any(|(name, _)| name == "Authorization"));
        assert!(body.contains(
            "client_assertion_type=urn%3Aietf%3Aparams%3Aoauth%3Aclient-assertion-type%3Ajwt-bearer"
        ));
        assert!(body.contains("client_assertion=eyJ.jwt.sig") && body.contains("client_id=svc"));
    }

    fn enterprise_machine() -> Machine {
        Machine::Enterprise(Enterprise {
            id_token: "id.tok.en".to_string(),
            idp_token_url: "https://idp.test/token".to_string(),
            idp_client_id: "beta-at-idp".to_string(),
            client_id: "beta-at-as".to_string(),
            token_url: "https://as.test/token".to_string(),
            issuer: "https://as.test".to_string(),
            ..Enterprise::default()
        })
    }

    #[test]
    fn the_enterprise_flow_trades_the_id_token_for_a_grant_and_the_grant_for_a_token() {
        let http = ScriptedHttp::default();
        http.says(
            200,
            r#"{"access_token":"jag","issued_token_type":"urn:ietf:params:oauth:token-type:id-jag","token_type":"N_A"}"#,
            &[],
        );
        http.says(200, TOKEN, &[]);
        let grant = issued(
            &http,
            &enterprise_machine(),
            "https://mcp.test/mcp",
            &Grant::default(),
            0,
        )
        .unwrap();
        assert_eq!(grant.access, "m2m");
        let (url, _, body) = sent(&http, 0);
        assert_eq!(url, "https://idp.test/token");
        for part in [
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange",
            "requested_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aid-jag",
            "audience=https%3A%2F%2Fas.test",
            "subject_token=id.tok.en",
            "subject_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aid_token",
            "client_id=beta-at-idp",
        ] {
            assert!(body.contains(part), "{part} in {body}");
        }
        let (url, _, body) = sent(&http, 1);
        assert_eq!(url, "https://as.test/token");
        assert!(body.starts_with(
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=jag"
        ));
        assert!(body.contains("client_id=beta-at-as"));
    }

    #[test]
    fn a_refused_exchange_says_to_sign_in_to_the_identity_provider_again() {
        let http = ScriptedHttp::default();
        http.says(
            400,
            r#"{"error":"invalid_grant","error_description":"token expired"}"#,
            &[],
        );
        let error = issued(
            &http,
            &enterprise_machine(),
            "https://mcp.test/mcp",
            &Grant::default(),
            0,
        )
        .unwrap_err();
        assert!(error.contains("token expired") && error.contains("fresh ID token"));
        assert_eq!(http.calls.lock().unwrap().len(), 1);
    }
}
