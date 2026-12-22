use super::{LARGEST, decoded, field};
use crate::door::Door;
use crate::site::{Site, serve};
use access::{Admitted, Begun, Identity, Principal, Role, SignOn};
use httpd::Server;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn a_query_is_read_by_name_and_decoded() {
    let query = "code=a%20b%2Bc&state=x+y&code=second";
    assert_eq!(field(query, "code").as_deref(), Some("a b+c"));
    assert_eq!(field(query, "state").as_deref(), Some("x y"));
    assert_eq!(field(query, "cod"), None);
    assert_eq!(decoded("%zz%4"), "??");
}

struct Nobody;

impl Identity for Nobody {
    fn identify(&self, _: &str) -> Option<Principal> {
        None
    }

    fn mark(&self, credential: &str) -> Option<String> {
        self.identify(credential)
            .map(|_| format!("mark of {credential}"))
    }

    fn marked(&self, mark: &str) -> Option<Principal> {
        self.identify(mark.strip_prefix("mark of ")?)
    }
}

struct Posting(bool);

impl SignOn for Posting {
    fn begin(&self, _: Option<std::net::IpAddr>) -> Result<Begun, String> {
        Ok(Begun {
            url: "https://id.acme.com/sso?SAMLRequest=x".to_string(),
            state: "st".to_string(),
        })
    }

    fn finish(&self, state: &str, answer: &str) -> Result<Admitted, String> {
        assert_eq!(state, "st");
        if answer != "a+b" {
            return Err("refused".to_string());
        }
        Ok(Admitted {
            principal: Principal {
                id: "sso:1".to_string(),
                name: "bia@acme.com".to_string(),
                role: Role::Operator,
            },
            lasts: Duration::from_secs(60),
        })
    }

    fn posted(&self) -> bool {
        self.0
    }

    fn metadata(&self) -> Option<String> {
        self.0.then(|| "<md/>".to_string())
    }
}

fn site(posted: bool) -> Server {
    serve(Site {
        documents: None,
        calls: crate::Calls::default(),
        people: None,
        browsers: None,
        terminals: None,
        address: "127.0.0.1:0".to_string(),
        url: Some("https://agents.acme.com".to_string()),
        door: Door::new(Arc::new(Nobody)),
        private: true,
        sign_on: Some(Arc::new(Posting(posted))),
        provisioned: None,
        noted: Box::new(|_, _| {}),
        board: None,
    })
    .unwrap()
}

fn asked(server: &Server, first: &str, cookie: &str, body: &str) -> String {
    let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    let length = body.len();
    let head = format!("{first} HTTP/1.1\r\nHost: agents.acme.com\r\nCookie: {cookie}");
    let origin = "Origin: https://id.acme.com";
    write!(
        socket,
        "{head}\r\n{origin}\r\nContent-Length: {length}\r\n\r\n{body}"
    )
    .unwrap();
    let mut answer = String::new();
    let _ = socket.read_to_string(&mut answer);
    answer
}

const SAML: &str = "POST /api/sso/saml";
const RIGHT: &str = "SAMLResponse=a%2Bb&RelayState=st";

#[test]
fn a_posted_answer_enters_only_in_the_browser_that_asked() {
    let server = site(true);
    let begun = asked(&server, "GET /api/sso", "", "");
    assert!(begun.contains("sign=st; Path=/api/sso; HttpOnly; Max-Age=600; SameSite=None; Secure"));
    for (cookie, body) in [
        ("", RIGHT),
        ("sign=other", RIGHT),
        ("sign=st", "SAMLResponse=a%2Bb"),
        ("sign=", "SAMLResponse=a%2Bb&RelayState="),
        ("sign=st", "SAMLResponse=x&RelayState=st"),
    ] {
        let refused = asked(&server, SAML, cookie, body);
        assert!(refused.starts_with("HTTP/1.1 403"), "{cookie} {body}");
        assert!(!refused.contains("entry="), "{cookie} {body}");
    }
    let entered = asked(&server, SAML, "sign=st", RIGHT);
    assert!(entered.starts_with("HTTP/1.1 200"), "{entered}");
    assert!(entered.contains("entry=") && entered.contains("SameSite=Strict"));
    let large = "x".repeat(LARGEST + 1);
    assert!(asked(&server, SAML, "sign=st", &large).starts_with("HTTP/1.1 413"));
    let shown = asked(&server, "GET /api/sso/metadata", "", "");
    assert!(shown.contains("samlmetadata+xml") && shown.ends_with("<md/>"));
    let query = asked(
        &server,
        "GET /api/sso/back?state=st&code=a%2Bb",
        "sign=st",
        "",
    );
    assert!(query.starts_with("HTTP/1.1 404"));
    server.stop();
}

#[test]
fn a_sign_on_that_answers_by_address_takes_nothing_posted() {
    let server = site(false);
    let begun = asked(&server, "GET /api/sso", "", "");
    assert!(begun.contains("SameSite=Lax; Secure"), "{begun}");
    assert!(asked(&server, SAML, "sign=st", RIGHT).starts_with("HTTP/1.1 404"));
    assert!(asked(&server, "GET /api/sso/metadata", "", "").starts_with("HTTP/1.1 404"));
    let query = asked(
        &server,
        "GET /api/sso/back?state=st&code=a%2Bb",
        "sign=st",
        "",
    );
    assert!(query.starts_with("HTTP/1.1 200"));
    server.stop();
}
