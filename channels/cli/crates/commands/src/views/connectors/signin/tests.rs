use super::*;
use sdk::ports::Reply;
use testkit::Bench;

const RESOURCE_META: &str = r#"{"resource":"https://mcp.test/mcp","authorization_servers":["https://as.test/"],"scopes_supported":["read","write"]}"#;
const SERVER_META: &str = r#"{"authorization_endpoint":"https://as.test/authorize","token_endpoint":"https://as.test/token","registration_endpoint":"https://as.test/register"}"#;

fn server() -> Server {
    Server {
        issuer: "https://as.test".to_string(),
        authorize: "https://as.test/authorize".to_string(),
        token: "https://as.test/token".to_string(),
        register: "https://as.test/register".to_string(),
        scopes: vec!["read".to_string(), "write".to_string()],
        names_itself: false,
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
    assert!(oauth::described(&appended, "https://as.test/tenant").is_some());
}
