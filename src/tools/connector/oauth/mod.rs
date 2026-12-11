mod machine;

pub use machine::{Credentials, Enterprise, Machine, issued};

use super::mcp::{Challenge, challenged};
use crate::ai_providers::support::oauth::query;
use json::Value;
use sdk::ports::Http;

const RESOURCE: &str = "/.well-known/oauth-protected-resource";
const SERVERS: [&str; 2] = [
    "/.well-known/oauth-authorization-server",
    "/.well-known/openid-configuration",
];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Server {
    pub issuer: String,
    pub authorize: String,
    pub token: String,
    pub register: String,
    pub scopes: Vec<String>,
    pub names_itself: bool,
}

fn accept() -> Vec<(String, String)> {
    vec![("Accept".to_string(), "application/json".to_string())]
}

fn fetched(http: &dyn Http, url: &str) -> Option<Value> {
    let reply = http.get(url, &accept()).ok()?;
    let found = (reply.status == 200).then(|| json::parse(&reply.body).ok());
    found.flatten().filter(|value| value.as_object().is_some())
}

fn text(value: &Value, key: &str) -> String {
    let found = value.get(key).and_then(Value::as_str);
    found.unwrap_or("").to_string()
}

fn texts(value: &Value, key: &str) -> Vec<String> {
    let listed = value.get(key).and_then(Value::as_array).unwrap_or_default();
    let strings = listed.iter().filter_map(Value::as_str);
    strings.map(str::to_string).collect()
}

pub fn parts(url: &str) -> (&str, &str) {
    let after = url.find("://").map_or(0, |at| at + 3);
    let slash = url[after..].find('/').map_or(url.len(), |at| at + after);
    (&url[..slash], url[slash..].trim_end_matches('/'))
}

pub fn safe(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://localhost")
}

fn same_issuer(found: &Value, issuer: &str) -> bool {
    let named = text(found, "issuer");
    named.is_empty() || named.trim_end_matches('/') == issuer
}

pub fn described(http: &dyn Http, issuer: &str) -> Option<Value> {
    let (origin, path) = parts(issuer);
    let inserted = SERVERS.iter().map(|known| format!("{origin}{known}{path}"));
    let appended = SERVERS.iter().map(|known| format!("{issuer}{known}"));
    let appended = appended.filter(|_| !path.is_empty());
    let mut all = inserted.chain(appended);
    all.find_map(|url| fetched(http, &url).filter(|found| same_issuer(found, issuer)))
}

fn protected(http: &dyn Http, url: &str, challenge: Option<&Challenge>) -> Option<Value> {
    let (origin, path) = parts(url);
    let pointed = challenge.map(|found| found.resource_metadata.clone());
    let pointed = pointed.filter(|at| at.starts_with("https://") || at.starts_with(origin));
    let known = [
        format!("{origin}{RESOURCE}{path}"),
        format!("{origin}{RESOURCE}"),
    ];
    let mut all = pointed.into_iter().chain(known);
    all.find_map(|at| fetched(http, &at))
}

pub fn discovered(http: &dyn Http, url: &str) -> Option<Server> {
    let challenge = challenged(http, url);
    let resource = protected(http, url, challenge.as_ref());
    let (origin, _) = parts(url);
    let issuer = resource
        .as_ref()
        .and_then(|found| texts(found, "authorization_servers").into_iter().next())
        .unwrap_or_else(|| origin.to_string());
    let issuer = issuer.trim_end_matches('/').to_string();
    let described = described(http, &issuer)?;
    let asked = challenge.map(|found| found.scope).unwrap_or_default();
    let scopes = match asked.is_empty() {
        true => resource.map_or(Vec::new(), |found| texts(&found, "scopes_supported")),
        false => asked,
    };
    Some(Server {
        authorize: text(&described, "authorization_endpoint"),
        token: text(&described, "token_endpoint"),
        register: text(&described, "registration_endpoint"),
        issuer: match text(&described, "issuer") {
            empty if empty.is_empty() => issuer,
            named => named,
        },
        scopes,
        names_itself: described.get("authorization_response_iss_parameter_supported")
            == Some(&Value::Bool(true)),
    })
}

pub fn answered_by(server: &Server, answer: &str) -> Result<(), String> {
    let pairs = query(answer);
    let said = pairs.iter().find(|(key, _)| key == "iss");
    match (said, server.names_itself) {
        (Some((_, issuer)), _) if *issuer == server.issuer => Ok(()),
        (Some(_), _) => Err(
            "the sign-in answer came from another authorization server than the one asked, so it was dropped; start the sign-in again".to_string(),
        ),
        (None, true) => Err(
            "the sign-in answer did not name the server that sent it, as that server promises to, so it was dropped; start the sign-in again".to_string(),
        ),
        (None, false) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::ScriptedHttp;

    const SERVER_META: &str = r#"{"issuer":"https://as.test","authorization_endpoint":"https://as.test/authorize","token_endpoint":"https://as.test/token"}"#;

    #[test]
    fn the_challenge_points_at_the_metadata_and_its_scopes_win_over_the_published_ones() {
        let http = ScriptedHttp::default();
        http.says(
            401,
            "",
            &[(
                "WWW-Authenticate",
                r#"Bearer resource_metadata="https://meta.test/prm", scope="files:read""#,
            )],
        );
        http.says(
            200,
            r#"{"authorization_servers":["https://as.test/"],"scopes_supported":["all"]}"#,
            &[],
        );
        http.says(200, SERVER_META, &[]);
        let server = discovered(&http, "https://mcp.test/mcp").unwrap();
        assert_eq!(server.issuer, "https://as.test");
        assert_eq!(server.token, "https://as.test/token");
        assert_eq!(server.scopes, ["files:read"]);
        let calls = http.calls.lock().unwrap();
        assert_eq!(calls[1].0, "https://meta.test/prm");
        assert_eq!(
            calls[2].0,
            "https://as.test/.well-known/oauth-authorization-server"
        );
    }

    fn signing_with(names_itself: bool) -> Server {
        Server {
            issuer: "https://as.test".to_string(),
            names_itself,
            ..Server::default()
        }
    }

    #[test]
    fn an_answer_is_taken_only_from_the_server_the_sign_in_was_sent_to() {
        let promised = signing_with(true);
        assert!(answered_by(&promised, "code=c&state=s&iss=https%3A%2F%2Fas.test").is_ok());
        let missing = answered_by(&promised, "code=c&state=s").unwrap_err();
        assert!(missing.contains("did not name"));
        let other = answered_by(&promised, "code=c&iss=https%3A%2F%2Fevil.test").unwrap_err();
        assert!(other.contains("another authorization server"));
        let unadorned = signing_with(false);
        assert!(answered_by(&unadorned, "code=c&state=s").is_ok());
        assert!(answered_by(&unadorned, "code=c&iss=https%3A%2F%2Fevil.test").is_err());
    }

    #[test]
    fn the_issuer_is_compared_exactly_with_no_normalization() {
        let server = signing_with(true);
        for near in [
            "https://as.test/",
            "HTTPS://as.test",
            "https://AS.test",
            "https://as.test:443",
        ] {
            let asked = format!("iss={}", near);
            assert!(answered_by(&server, &asked).is_err(), "{near}");
        }
    }

    #[test]
    fn the_metadata_says_whether_the_server_names_itself_in_its_answers() {
        let http = ScriptedHttp::default();
        http.says(404, "", &[]);
        http.says(404, "", &[]);
        http.says(404, "", &[]);
        let promising = SERVER_META.replace(
            r#""issuer""#,
            r#""authorization_response_iss_parameter_supported":true,"issuer""#,
        );
        http.says(200, &promising, &[]);
        let server = discovered(&http, "https://as.test/mcp").unwrap();
        assert!(server.names_itself);
    }

    #[test]
    fn metadata_from_another_issuer_is_not_trusted() {
        let http = ScriptedHttp::default();
        let other = SERVER_META.replace(
            r#""issuer":"https://as.test""#,
            r#""issuer":"https://evil.test""#,
        );
        http.says(200, &other, &[]);
        http.says(404, "", &[]);
        assert!(described(&http, "https://as.test").is_none());
    }
}
