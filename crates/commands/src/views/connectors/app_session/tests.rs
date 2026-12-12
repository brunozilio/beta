use super::super::catalog::Signin;
use super::super::catalog::testing::find;
use super::{AppSession, account, catch, cookies, merged, secret, started};
use sdk::ports::{Chunks, Head, Headers, Http, Reply};
use std::sync::Mutex;

type Answer = (
    &'static str,
    u16,
    Vec<(&'static str, &'static str)>,
    &'static str,
);
type Sent = (String, Vec<(String, String)>, String);

struct Figma {
    answers: Vec<Answer>,
    sent: Mutex<Vec<Sent>>,
}

impl Figma {
    fn found(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
    ) -> (u16, Vec<(String, String)>, String) {
        let mut sent = self.sent.lock().unwrap_or_else(|held| held.into_inner());
        sent.push((url.to_string(), headers.to_vec(), body.to_string()));
        let answer = self.answers.iter().find(|(at, ..)| url.ends_with(at));
        answer.map_or(
            (404, Vec::new(), String::new()),
            |(_, status, headers, body)| {
                let owned = headers
                    .iter()
                    .map(|(name, value)| (name.to_string(), value.to_string()));
                (*status, owned.collect(), body.to_string())
            },
        )
    }
}

impl Http for Figma {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        let (status, _, body) = self.found(url, headers, body);
        Ok(Reply { status, body })
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        self.post(url, headers, "")
    }

    fn stream(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        let (status, headers, body) = self.found(url, headers, body);
        let head = Head { status, headers };
        chunks(&head, body.as_bytes());
        Ok(head)
    }
}

fn figma() -> AppSession {
    match find("figma").unwrap().signin {
        Signin::Session(session) => session,
        _ => panic!("Figma signs in with its app session"),
    }
}

#[test]
fn the_sign_in_starts_as_the_desktop_app_and_keeps_the_cookies_it_was_given() {
    let site = Figma {
        answers: vec![(
            "/api/session/app_auth",
            200,
            vec![
                ("set-cookie", "figma.session=s1; Path=/; HttpOnly"),
                ("Set-Cookie", "product_locale=%22en%22; Path=/"),
            ],
            r#"{"meta":{"id":"abc","app_type":"desktop"}}"#,
        )],
        sent: Mutex::default(),
    };
    let (id, held) = started(&site, &figma()).unwrap();
    assert_eq!(
        (id.as_str(), held.as_str()),
        ("abc", "figma.session=s1; product_locale=%22en%22")
    );
    let sent = site.sent.lock().unwrap();
    assert_eq!(sent[0].0, "https://www.figma.com/api/session/app_auth");
    assert_eq!(sent[0].2, r#"{"app_type":"desktop"}"#);
    let asked = catch(&figma(), &id);
    assert_eq!(
        asked.url,
        "https://www.figma.com/app_auth/abc/grant?desktop_protocol=figma"
    );
    assert_eq!(
        asked.pattern,
        "https://www.figma.com/api/session/app_auth/abc/grant*"
    );
    assert!(
        asked
            .renames
            .iter()
            .any(|(find, replace)| find.contains("desktop") && !replace.contains("{name}"))
    );
}

#[test]
fn the_redeemed_cookies_replace_the_held_ones_by_name_and_keep_their_order() {
    let fresh = Head {
        status: 200,
        headers: vec![
            (
                "set-cookie".to_string(),
                "figma.session=s2; Path=/; HttpOnly".to_string(),
            ),
            (
                "set-cookie".to_string(),
                "figma.authn=t1; Expires=Tue, 05 Jan 2027 11:52:01 GMT; Secure".to_string(),
            ),
        ],
    };
    let held = "figma.session=s1; locale=en";
    assert_eq!(
        merged(held, &cookies(&fresh)),
        "figma.session=s2; locale=en; figma.authn=t1"
    );
    assert_eq!(
        secret(r#"{"meta":{"g_secret":"g1"}}"#),
        Ok("g1".to_string())
    );
    assert!(secret(r#"{"meta":{}}"#).is_err());
}

#[test]
fn a_session_names_its_account_and_one_still_signed_out_is_refused() {
    let signed = Figma {
        answers: vec![
            (
                "/api/session/state",
                200,
                Vec::new(),
                r#"{"meta":{"users":[{"id":"7","handle":"Ana"}]}}"#,
            ),
            ("/api/user/state?fuid=7", 200, Vec::new(), "{}"),
        ],
        sent: Mutex::default(),
    };
    assert_eq!(
        account(&signed, &figma(), "figma.session=s1"),
        Ok("Ana".to_string())
    );
    let sent = signed.sent.lock().unwrap();
    let cookie = |(_, headers, _): &Sent| {
        headers
            .iter()
            .any(|(name, value)| name == "Cookie" && value == "figma.session=s1")
    };
    assert!(sent.iter().all(cookie));
    let waiting = Figma {
        answers: vec![("/api/session/state", 202, Vec::new(), "")],
        sent: Mutex::default(),
    };
    assert!(account(&waiting, &figma(), "figma.session=s1").is_err());
}
