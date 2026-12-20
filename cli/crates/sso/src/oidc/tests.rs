use super::{Oidc, form};
use crate::Settings;
use access::{Role, SignOn};
use encoding::base64;
use encoding::sha256::sha256;
use sdk::ports::{Chunks, Clock, Head, Headers, Http, Random, Reply};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const ISSUER: &str = "https://id.acme.com";

#[derive(Default)]
struct Provider {
    nonce: Mutex<String>,
    sent: Mutex<Vec<String>>,
    groups: Mutex<Option<String>>,
    who: Mutex<Option<String>>,
}

fn ok(body: String) -> Result<Reply, String> {
    Ok(Reply { status: 200, body })
}

impl Http for Provider {
    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        if url.ends_with("/userinfo") {
            assert_eq!(headers[0].1, "Bearer at");
            return ok(r#"{"sub":"42","groups":["leads"]}"#.to_string());
        }
        assert_eq!(url, format!("{ISSUER}/.well-known/openid-configuration"));
        ok(format!(
            r#"{{"issuer":"{ISSUER}","authorization_endpoint":"{ISSUER}/auth","token_endpoint":"{ISSUER}/token","userinfo_endpoint":"{ISSUER}/userinfo"}}"#
        ))
    }

    fn post(&self, url: &str, _: &Headers, body: &str) -> Result<Reply, String> {
        assert_eq!(url, format!("{ISSUER}/token"));
        self.sent.lock().unwrap().push(body.to_string());
        let nonce = self.nonce.lock().unwrap().clone();
        let groups = self.groups.lock().unwrap().clone();
        let groups = groups.map_or(String::new(), |list| format!(r#","groups":{list}"#));
        let who = self.who.lock().unwrap().clone();
        let who = who.unwrap_or_else(|| r#""email":"ana@acme.com""#.to_string());
        let claims = format!(
            r#"{{"iss":"{ISSUER}","aud":"agents","sub":"42",{who},"exp":5000,"nonce":"{nonce}"{groups}}}"#
        );
        let token = base64::encode_url(claims.as_bytes());
        ok(format!(
            r#"{{"access_token":"at","id_token":"e30.{}.sig"}}"#,
            token.trim_end_matches('=')
        ))
    }

    fn stream(&self, _: &str, _: &Headers, _: &str, _: Chunks) -> Result<Head, String> {
        Err("no streams".to_string())
    }
}

struct Now(AtomicI64);

impl Clock for Now {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn sleep(&self, _: u64) {}
}

struct Counting(AtomicUsize);

impl Random for Counting {
    fn token(&self, length: usize) -> String {
        let next = self.0.fetch_add(1, Ordering::SeqCst);
        format!("{next:0>length$}")
    }

    fn uuid(&self) -> String {
        self.token(32)
    }

    fn fraction(&self) -> f64 {
        0.5
    }
}

fn oidc() -> (Oidc, Arc<Provider>, Arc<Now>) {
    let provider = Arc::new(Provider::default());
    let now = Arc::new(Now(AtomicI64::new(1_000_000)));
    let given = r#"{"issuer":"https://id.acme.com","client":"agents","secret":"S","roles":{"devs":"operator","leads":"admin"}}"#;
    let settings = Settings::read(&json::parse(given).unwrap(), &|_| Some("top".into())).unwrap();
    let ports = (
        provider.clone() as Arc<dyn Http>,
        now.clone() as Arc<dyn Clock>,
        Arc::new(Counting(AtomicUsize::new(1))) as Arc<dyn Random>,
    );
    let back = "https://agents.acme.com/api/sso/back".to_string();
    (Oidc::new(settings, back, ports), provider, now)
}

fn field(query: &str, name: &str) -> String {
    let query = query.rsplit('?').next().unwrap();
    let start = format!("{name}=");
    let found = query.split('&').find_map(|each| each.strip_prefix(&start));
    found.unwrap().to_string()
}

#[test]
fn a_person_signs_in_with_the_role_of_their_group_and_the_answer_works_once() {
    let (oidc, provider, _) = oidc();
    let begun = oidc.begin(None).unwrap();
    assert!(
        begun
            .url
            .starts_with("https://id.acme.com/auth?response_type=code")
    );
    assert_eq!(field(&begun.url, "state"), begun.state);
    *provider.nonce.lock().unwrap() = field(&begun.url, "nonce");
    *provider.groups.lock().unwrap() = Some(r#"["devs"]"#.to_string());
    let admitted = oidc.finish(&begun.state, "c&1").unwrap();
    assert_eq!(admitted.principal.id, "sso:42");
    assert_eq!(admitted.principal.name, "ana@acme.com");
    assert_eq!(admitted.principal.role, Role::Operator);
    let sent = provider.sent.lock().unwrap()[0].clone();
    assert!(
        sent.contains("code=c%261") && sent.contains("client_secret=top"),
        "{sent}"
    );
    let challenge = base64::encode_url(&sha256(field(&sent, "code_verifier").as_bytes()));
    let given = field(&begun.url, "code_challenge");
    assert_eq!(given, challenge.trim_end_matches('='));
    assert!(oidc.finish(&begun.state, "c&1").is_err());
}

#[test]
fn groups_missing_from_the_token_are_asked_of_the_provider() {
    let (oidc, provider, _) = oidc();
    let begun = oidc.begin(None).unwrap();
    *provider.nonce.lock().unwrap() = field(&begun.url, "nonce");
    let admitted = oidc.finish(&begun.state, "c").unwrap();
    assert_eq!(admitted.principal.role, Role::Admin);
}

#[test]
fn nobody_enters_without_a_group_late_or_with_the_answer_to_another_sign_in() {
    let (oidc, provider, now) = oidc();
    *provider.groups.lock().unwrap() = Some(r#"["sales"]"#.to_string());
    let begun = oidc.begin(None).unwrap();
    *provider.nonce.lock().unwrap() = field(&begun.url, "nonce");
    let problem = oidc.finish(&begun.state, "c").unwrap_err();
    assert!(problem.contains("ana@acme.com"), "{problem}");
    let other = oidc.begin(None).unwrap();
    assert!(oidc.finish(&other.state, "c").is_err());
    let late = oidc.begin(None).unwrap();
    now.0.fetch_add(11 * 60_000, Ordering::SeqCst);
    assert!(
        oidc.finish(&late.state, "c")
            .unwrap_err()
            .contains("too long")
    );
    assert!(oidc.finish("guess", "c").is_err());
}

#[test]
fn a_form_escapes_everything_but_plain_letters() {
    assert_eq!(form(&[("a", "x y&z=é")]), "a=x%20y%26z%3D%C3%A9");
}

#[test]
fn sign_ins_left_unfinished_give_way_to_a_new_one_instead_of_refusing_it() {
    let (oidc, provider, now) = oidc();
    let first = oidc.begin(None).unwrap();
    now.0.fetch_add(1, Ordering::SeqCst);
    for _ in 0..1_000 {
        oidc.begin(None).unwrap();
    }
    let begun = oidc.begin(None).unwrap();
    *provider.nonce.lock().unwrap() = field(&begun.url, "nonce");
    assert!(oidc.finish(&begun.state, "c").is_ok());
    assert!(oidc.finish(&first.state, "c").is_err());
}

#[test]
fn an_unverified_email_or_a_display_name_never_names_the_person() {
    let (oidc, provider, _) = oidc();
    for (who, name) in [
        (r#""email":"bia@acme.com","email_verified":false"#, "42"),
        (
            r#""email":"bia@acme.com","email_verified":true"#,
            "bia@acme.com",
        ),
        (
            r#""email":"bia@acme.com","email_verified":false,"preferred_username":"ana""#,
            "ana",
        ),
        (r#""name":"bia@acme.com""#, "42"),
    ] {
        *provider.who.lock().unwrap() = Some(who.to_string());
        let begun = oidc.begin(None).unwrap();
        *provider.nonce.lock().unwrap() = field(&begun.url, "nonce");
        let admitted = oidc.finish(&begun.state, "c").unwrap();
        assert_eq!(admitted.principal.name, name, "{who}");
    }
}

#[test]
fn one_address_flooding_sign_ins_never_pushes_out_another_address_s() {
    let (oidc, provider, now) = oidc();
    let from = |last| Some(IpAddr::V4(Ipv4Addr::new(203, 0, 113, last)));
    let mine = oidc.begin(from(2)).unwrap();
    now.0.fetch_add(1, Ordering::SeqCst);
    for _ in 0..2_000 {
        oidc.begin(from(1)).unwrap();
    }
    *provider.nonce.lock().unwrap() = field(&mine.url, "nonce");
    assert!(oidc.finish(&mine.state, "c").is_ok());
}
