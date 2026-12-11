use builtin::ai_providers::support::oauth::{challenge, form};
use builtin::tools::connector::grant::{self, Grant};
use harness::Host;
use json::Value;
use sdk::ports::Http;
use sys::tr;

const PATH: &str = "/callback";
const RESOURCE: &str = "/.well-known/oauth-protected-resource";
const SERVERS: [&str; 2] = [
    "/.well-known/oauth-authorization-server",
    "/.well-known/openid-configuration",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub authorize: String,
    pub token: String,
    pub register: String,
    pub scopes: Vec<String>,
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

fn safe(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://localhost")
}

fn described(http: &dyn Http, issuer: &str) -> Option<Value> {
    let (origin, path) = parts(issuer);
    let inserted = SERVERS.iter().map(|known| format!("{origin}{known}{path}"));
    let appended = SERVERS.iter().map(|known| format!("{issuer}{known}"));
    let appended = appended.filter(|_| !path.is_empty());
    inserted.chain(appended).find_map(|url| fetched(http, &url))
}

pub fn discovered(http: &dyn Http, url: &str) -> Result<Server, String> {
    let (origin, path) = parts(url);
    let resource = fetched(http, &format!("{origin}{RESOURCE}{path}"))
        .or_else(|| fetched(http, &format!("{origin}{RESOURCE}")));
    let issuer = resource
        .as_ref()
        .and_then(|found| texts(found, "authorization_servers").into_iter().next())
        .unwrap_or_else(|| origin.to_string());
    let described = described(http, issuer.trim_end_matches('/')).ok_or_else(|| {
        tr!("the server does not describe an OAuth sign-in; connect it with a token instead")
    })?;
    let server = Server {
        authorize: text(&described, "authorization_endpoint"),
        token: text(&described, "token_endpoint"),
        register: text(&described, "registration_endpoint"),
        scopes: resource.map_or(Vec::new(), |found| texts(&found, "scopes_supported")),
    };
    if !safe(&server.authorize) || !safe(&server.token) {
        return Err(
            tr!("the server's sign-in addresses are not https; it is not safe to sign in")
                .to_string(),
        );
    }
    if !safe(&server.register) {
        return Err(tr!(
            "the server does not register new clients by itself; connect it with a token instead"
        )
        .to_string());
    }
    Ok(server)
}

pub fn registered(http: &dyn Http, server: &Server, redirect: &str) -> Result<Grant, String> {
    let strings = |items: &[&str]| {
        Value::Array(
            items
                .iter()
                .map(|item| Value::String((*item).to_string()))
                .collect(),
        )
    };
    let body = Value::Object(vec![
        (
            "client_name".to_string(),
            Value::String(sys::brand::name().to_string()),
        ),
        ("redirect_uris".to_string(), strings(&[redirect])),
        (
            "grant_types".to_string(),
            strings(&["authorization_code", "refresh_token"]),
        ),
        ("response_types".to_string(), strings(&["code"])),
        (
            "token_endpoint_auth_method".to_string(),
            Value::String("none".to_string()),
        ),
    ]);
    let mut headers = accept();
    headers.push(("Content-Type".to_string(), "application/json".to_string()));
    let reply = http.post(&server.register, &headers, &body.to_json())?;
    let answer = json::parse(&reply.body).unwrap_or(Value::Null);
    let client_id = text(&answer, "client_id");
    if client_id.is_empty() {
        return Err(tr!(
            "the server refused to register this program ({}); connect it with a token instead",
            reply.status
        ));
    }
    Ok(Grant {
        token_url: server.token.clone(),
        client_id,
        client_secret: text(&answer, "client_secret"),
        ..Grant::default()
    })
}

pub struct Asked<'a> {
    pub client: &'a Grant,
    pub redirect: &'a str,
    pub state: &'a str,
    pub verifier: &'a str,
    pub resource: &'a str,
}

pub fn authorize(server: &Server, asked: &Asked) -> String {
    let scopes = server.scopes.join(" ");
    let challenge = challenge(asked.verifier);
    let mut pairs = vec![
        ("response_type", "code"),
        ("client_id", asked.client.client_id.as_str()),
        ("redirect_uri", asked.redirect),
        ("state", asked.state),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("resource", asked.resource),
    ];
    if !scopes.is_empty() {
        pairs.push(("scope", scopes.as_str()));
    }
    let mark = if server.authorize.contains('?') {
        '&'
    } else {
        '?'
    };
    format!("{}{mark}{}", server.authorize, form(&pairs))
}

fn exchanged(host: &Host, asked: &Asked, code: &str) -> Result<Grant, String> {
    let client = asked.client;
    let mut pairs = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", asked.redirect),
        ("client_id", client.client_id.as_str()),
        ("code_verifier", asked.verifier),
        ("resource", asked.resource),
    ];
    if !client.client_secret.is_empty() {
        pairs.push(("client_secret", client.client_secret.as_str()));
    }
    let mut headers = accept();
    let form_type = "application/x-www-form-urlencoded".to_string();
    headers.push(("Content-Type".to_string(), form_type));
    let reply = host.http.post(&client.token_url, &headers, &form(&pairs))?;
    grant::tokens(&reply.body, host.clock.now_ms(), client)
}

pub fn mcp(host: &Host, url: &str) -> Result<Grant, String> {
    let server = discovered(host.http, url)?;
    let listened = host.callback.listen(0, PATH)?;
    let client = registered(host.http, &server, &listened.redirect)?;
    let (state, verifier) = (host.random.token(32), host.random.token(64));
    let asked = Asked {
        client: &client,
        redirect: &listened.redirect,
        state: &state,
        verifier: &verifier,
        resource: url,
    };
    host.browser.open(&authorize(&server, &asked), None)?;
    let arrived = host.callback.next(listened.listener, &state, &[])?;
    let code = host.callback.code(arrived.answer);
    let signed = code.and_then(|code| exchanged(host, &asked, &code));
    host.callback
        .finish(arrived.answer, signed.as_ref().err().map(String::as_str))?;
    signed
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::ports::Reply;
    use testkit::Bench;

    const RESOURCE_META: &str = r#"{"resource":"https://mcp.test/mcp","authorization_servers":["https://as.test/"],"scopes_supported":["read","write"]}"#;
    const SERVER_META: &str = r#"{"authorization_endpoint":"https://as.test/authorize","token_endpoint":"https://as.test/token","registration_endpoint":"https://as.test/register"}"#;

    fn server() -> Server {
        Server {
            authorize: "https://as.test/authorize".to_string(),
            token: "https://as.test/token".to_string(),
            register: "https://as.test/register".to_string(),
            scopes: vec!["read".to_string(), "write".to_string()],
        }
    }

    #[test]
    fn an_address_splits_into_its_origin_and_its_path() {
        assert_eq!(
            parts("https://mcp.test/v1/mcp/"),
            ("https://mcp.test", "/v1/mcp")
        );
        assert_eq!(parts("https://mcp.test"), ("https://mcp.test", ""));
    }

    #[test]
    fn the_sign_in_is_found_from_what_the_server_publishes() {
        let bench = Bench::default();
        bench.reply(200, RESOURCE_META);
        bench.reply(200, SERVER_META);
        assert_eq!(discovered(&bench, "https://mcp.test/mcp"), Ok(server()));
    }

    #[test]
    fn a_server_without_oauth_or_with_plain_addresses_is_refused_with_what_to_do() {
        let bench = Bench::default();
        for _ in 0..4 {
            bench.reply(404, "");
        }
        let none = discovered(&bench, "https://mcp.test/mcp").unwrap_err();
        assert!(none.contains("token instead"));
        bench.reply(404, "");
        bench.reply(404, "");
        bench.reply(
            200,
            &SERVER_META.replace("https://as.test/token", "http://as.test/token"),
        );
        let plain = discovered(&bench, "https://mcp.test/mcp").unwrap_err();
        assert!(plain.contains("not https"));
    }

    #[test]
    fn registering_keeps_the_client_and_the_token_address_and_a_refusal_is_an_error() {
        let bench = Bench::default();
        bench.reply(201, r#"{"client_id":"c1"}"#);
        let client = registered(&bench, &server(), "http://localhost:1/callback").unwrap();
        assert_eq!(client.client_id, "c1");
        assert_eq!(client.token_url, "https://as.test/token");
        bench.reply(403, "{}");
        assert!(registered(&bench, &server(), "http://localhost:1/callback").is_err());
    }

    #[test]
    fn the_browser_is_sent_with_the_challenge_the_state_and_the_resource() {
        let client = Grant {
            client_id: "c1".to_string(),
            ..Grant::default()
        };
        let asked = Asked {
            client: &client,
            redirect: "http://localhost:1/callback",
            state: "s1",
            verifier: "v1",
            resource: "https://mcp.test/mcp",
        };
        let url = authorize(&server(), &asked);
        assert!(url.starts_with("https://as.test/authorize?response_type=code&client_id=c1"));
        assert!(url.contains("code_challenge_method=S256") && url.contains("state=s1"));
        assert!(url.contains("resource=https%3A%2F%2Fmcp.test%2Fmcp"));
        assert!(url.contains("scope=read") && !url.contains("v1&"));
    }

    struct Site(Vec<(&'static str, &'static str)>);

    impl Http for Site {
        fn post(&self, url: &str, _: &sdk::ports::Headers, _: &str) -> Result<Reply, String> {
            let found = self.0.iter().find(|(at, _)| *at == url);
            Ok(found.map_or_else(
                || Reply {
                    status: 404,
                    body: String::new(),
                },
                |(_, body)| Reply {
                    status: 200,
                    body: (*body).to_string(),
                },
            ))
        }

        fn get(&self, url: &str, headers: &sdk::ports::Headers) -> Result<Reply, String> {
            self.post(url, headers, "")
        }

        fn stream(
            &self,
            _: &str,
            _: &sdk::ports::Headers,
            _: &str,
            _: sdk::ports::Chunks,
        ) -> Result<sdk::ports::Head, String> {
            Err("no streams here".to_string())
        }
    }

    #[test]
    fn an_issuer_with_a_path_is_described_at_the_well_known_address_before_its_path() {
        let site = Site(vec![
            (
                "https://mcp.test/.well-known/oauth-protected-resource/v1/mcp",
                r#"{"authorization_servers":["https://mcp.test/v1/mcp"]}"#,
            ),
            (
                "https://mcp.test/.well-known/oauth-authorization-server/v1/mcp",
                SERVER_META,
            ),
        ]);
        let found = discovered(&site, "https://mcp.test/v1/mcp").unwrap();
        assert_eq!(found.register, "https://as.test/register");
        let appended = Site(vec![(
            "https://as.test/tenant/.well-known/openid-configuration",
            SERVER_META,
        )]);
        assert!(described(&appended, "https://as.test/tenant").is_some());
    }
}
