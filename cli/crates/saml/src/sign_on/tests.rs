use super::{AWAY, LATE, PLAIN, Ports, Saml};
use crate::settings::Settings;
use access::{Admitted, Role, SignOn};
use encoding::base64;
use sdk::ports::{Chunks, Clock, Files, Head, Headers, Http, Random, Reply};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const ANSWERS: &str = include_str!("answers.txt");
const NOW: i64 = 1_767_225_660_000;
const PLACE: &str = "/metadata.xml";

fn kept(name: &str) -> String {
    let mark = format!("=== {name}\n");
    let start = ANSWERS.find(&mark).unwrap() + mark.len();
    let rest = &ANSWERS[start..];
    let end = rest.find("\n=== ").unwrap_or(rest.trim_end().len());
    rest[..end].to_string()
}

struct Away(AtomicUsize);

impl Http for Away {
    fn get(&self, _: &str, _: &Headers) -> Result<Reply, String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err("no network".to_string())
    }

    fn post(&self, _: &str, _: &Headers, _: &str) -> Result<Reply, String> {
        Err("no network".to_string())
    }

    fn stream(&self, _: &str, _: &Headers, _: &str, _: Chunks) -> Result<Head, String> {
        Err("no network".to_string())
    }
}

struct Now(AtomicI64);

impl Clock for Now {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn sleep(&self, _: u64) {}
}

struct Drawn(AtomicUsize);

impl Random for Drawn {
    fn token(&self, _: usize) -> String {
        match self.0.fetch_add(1, Ordering::SeqCst) % 2 {
            0 => format!("state{}", self.0.load(Ordering::SeqCst)),
            _ => "r".to_string(),
        }
    }

    fn uuid(&self) -> String {
        String::new()
    }
}

struct Server {
    saml: Saml,
    files: Arc<testkit::Memory>,
    clock: Arc<Now>,
    http: Arc<Away>,
    notes: Arc<Mutex<Vec<String>>>,
}

fn server_with(settings: &str, metadata: &str) -> Server {
    let files = Arc::new(testkit::Memory::default());
    files.write(PLACE, &kept(metadata)).unwrap();
    let clock = Arc::new(Now(AtomicI64::new(NOW)));
    let http = Arc::new(Away(AtomicUsize::new(0)));
    let notes = Arc::new(Mutex::new(Vec::new()));
    let told = Arc::clone(&notes);
    let ports = Ports {
        http: http.clone(),
        files: files.clone(),
        clock: clock.clone(),
        random: Arc::new(Drawn(AtomicUsize::new(0))),
        noted: Arc::new(move |text: &str| told.lock().unwrap().push(text.to_string())),
    };
    let settings = Settings::read(&json::parse(settings).unwrap()).unwrap();
    let places = (
        "https://agents.acme.com/api/sso/metadata".to_string(),
        "https://agents.acme.com/api/sso/saml".to_string(),
    );
    Server {
        saml: Saml::new(settings, places, ports),
        files,
        clock,
        http,
        notes,
    }
}

const SETTINGS: &str =
    r#"{"saml":{"metadata":"/metadata.xml"},"roles":{"devs":"operator","leads":"admin"}}"#;

fn server(metadata: &str) -> Server {
    server_with(SETTINGS, metadata)
}

impl Server {
    fn answered(&self, text: &str) -> Result<Admitted, String> {
        let begun = self.saml.begin(None)?;
        self.saml
            .finish(&begun.state, &base64::encode(text.as_bytes()))
    }

    fn told(&self) -> String {
        self.notes.lock().unwrap().join("\n")
    }
}

#[test]
fn a_signed_answer_admits_the_person_with_the_role_of_their_group() {
    for name in ["good", "prefixes", "whole", "both", "entra"] {
        let server = server("metadata");
        let admitted = server.answered(&kept(name)).unwrap();
        assert_eq!(admitted.principal.id, "sso:u-42", "{name}");
        assert_eq!(admitted.principal.name, "ana@acme.com", "{name}");
        assert_eq!(admitted.principal.role, Role::Operator, "{name}");
        assert_eq!(admitted.lasts.as_secs(), 8 * 3600);
    }
    let adfs = server("metadata").answered(&kept("adfs")).unwrap();
    assert_eq!(adfs.principal.name, "u-42");
}

#[test]
fn an_answer_with_odd_characters_still_matches_its_signature() {
    let settings = r#"{"saml":{"metadata":"/metadata.xml"},"everyone":"viewer"}"#;
    let odd = server_with(settings, "metadata")
        .answered(&kept("odd"))
        .unwrap();
    assert_eq!(odd.principal.id, "sso:a&b <z> é");
    assert_eq!(odd.principal.name, "josé@acme.com");
}

#[test]
fn a_comment_inside_a_name_does_not_cut_it() {
    let admitted = server("metadata").answered(&kept("comment")).unwrap();
    assert_eq!(admitted.principal.id, "sso:admin@acme.com.evil.com");
}

#[test]
fn every_answer_that_should_not_open_the_server_is_refused_and_the_log_says_why() {
    for (name, why) in [
        ("stranger", "no certificate"),
        ("rotated", "no certificate"),
        ("expired", "it has expired"),
        ("early", "not valid yet"),
        ("audience", "another application"),
        ("anyone", "another application"),
        ("two-audiences", "another application"),
        ("recipient", "Recipient"),
        ("destination", "Destination"),
        ("issuer", "another identity provider"),
        ("response-issuer", "another identity provider"),
        ("unasked", "InResponseTo"),
        ("another-request", "InResponseTo"),
        ("no-authn", "signed in"),
        ("denied", "AuthnFailed"),
        ("transient-nameless", "persistent"),
        ("ended-session", "session has ended"),
        ("unsigned", "is signed"),
        ("sha1", "rsa-sha1"),
        ("sha1-digest", "digest uses"),
        ("hmac", "hmac"),
        ("transform", "unknown way"),
        ("empty-uri", "something else"),
        ("encrypted", "encryption off"),
        ("changed", "was changed"),
        ("renamed", "was changed"),
        ("two-assertions", "one assertion"),
    ] {
        let server = server("metadata");
        let refused = server.answered(&kept(name));
        assert_eq!(refused, Err(PLAIN.to_string()), "{name}");
        assert!(server.told().contains(why), "{name}: {}", server.told());
    }
}

#[test]
fn a_real_signature_wrapped_around_someone_else_opens_nothing() {
    for name in [
        "xsw1",
        "xsw2",
        "xsw3",
        "xsw4",
        "xsw5",
        "xsw6",
        "xsw7",
        "xsw8",
        "same-id",
        "moved-signature",
    ] {
        let server = server("metadata");
        let refused = server.answered(&kept(name));
        assert_eq!(refused, Err(PLAIN.to_string()), "{name}");
    }
}

#[test]
fn someone_without_a_listed_group_is_told_to_ask() {
    let refused = server("metadata").answered(&kept("no-groups")).unwrap_err();
    assert!(refused.contains("no group of theirs"), "{refused}");
}

#[test]
fn a_name_that_changes_at_every_sign_in_gives_way_to_the_email() {
    let admitted = server("metadata").answered(&kept("transient")).unwrap();
    assert_eq!(admitted.principal.id, "sso:ana@acme.com");
}

#[test]
fn the_company_s_session_shortens_the_one_here() {
    let admitted = server("metadata").answered(&kept("short-session")).unwrap();
    assert_eq!(admitted.lasts.as_secs(), 29 * 60);
}

#[test]
fn an_answer_opens_the_server_once_and_only_for_who_asked() {
    let server = server("metadata");
    let answer = base64::encode(kept("good").as_bytes());
    let begun = server.saml.begin(None).unwrap();
    assert!(
        begun
            .url
            .starts_with("https://id.acme.com/sso?SAMLRequest=")
    );
    assert!(server.saml.finish(&begun.state, &answer).is_ok());
    assert_eq!(
        server.saml.finish(&begun.state, &answer),
        Err(LATE.to_string())
    );
    assert_eq!(server.saml.finish("guess", &answer), Err(LATE.to_string()));
    assert_eq!(server.answered(&kept("good")), Err(PLAIN.to_string()));
    assert!(server.told().contains("already used"));
    let begun = server.saml.begin(None).unwrap();
    server.clock.0.fetch_add(11 * 60_000, Ordering::SeqCst);
    assert_eq!(
        server.saml.finish(&begun.state, &answer),
        Err(LATE.to_string())
    );
}

#[test]
fn a_certificate_the_company_changed_is_read_again_by_itself() {
    let server = server("metadata");
    assert!(server.answered(&kept("rotated")).is_err());
    server
        .files
        .write(PLACE, &kept("metadata-rotating"))
        .unwrap();
    assert!(server.answered(&kept("rotated")).is_err());
    server.clock.0.fetch_add(61_000, Ordering::SeqCst);
    assert!(server.answered(&kept("rotated")).is_ok());
}

#[test]
fn metadata_that_cannot_be_read_again_leaves_the_one_before() {
    let server = server("metadata");
    assert!(server.saml.begin(None).is_ok());
    server.files.remove(PLACE).unwrap();
    server.clock.0.fetch_add(2 * 3_600_000, Ordering::SeqCst);
    assert!(server.saml.begin(None).is_ok());
    assert!(server.told().contains("using the one read before"));
}

#[test]
fn metadata_that_would_not_be_safe_opens_no_sign_in() {
    for (name, why) in [
        ("metadata-weak", "1024"),
        ("metadata-curve", "not RSA"),
        ("metadata-ended", "validity"),
        ("metadata-plain", "https://"),
        ("good", "one identity provider"),
    ] {
        let server = server(name);
        assert_eq!(server.saml.begin(None), Err(AWAY.to_string()), "{name}");
        assert!(server.told().contains(why), "{name}: {}", server.told());
    }
    let settings = SETTINGS.replace(PLACE, "https://id.acme.com/metadata");
    let server = server_with(&settings, "metadata");
    assert!(server.saml.begin(None).is_err());
    assert_eq!(server.http.0.load(Ordering::SeqCst), 1);
}

#[test]
fn an_answer_that_is_not_one_is_refused_without_harm() {
    for wrong in ["", "x", "<a/>", "<samlp:Response/>", "\u{0}"] {
        let server = server("metadata");
        assert_eq!(server.answered(wrong), Err(PLAIN.to_string()), "{wrong:?}");
    }
    let server = server("metadata");
    let begun = server.saml.begin(None).unwrap();
    assert!(server.saml.finish(&begun.state, "%%%").is_err());
    assert!(server.saml.posted());
    assert!(server.saml.metadata().unwrap().contains("/api/sso/saml"));
}

#[test]
fn sign_ins_left_unfinished_give_way_to_a_new_one_instead_of_refusing_it() {
    let server = server("metadata");
    for _ in 0..1_000 {
        server.saml.begin(None).unwrap();
    }
    assert!(server.answered(&kept("good")).is_ok());
}

#[test]
fn one_address_flooding_sign_ins_never_pushes_out_another_address_s() {
    let server = server("metadata");
    let from = |last| Some(IpAddr::V4(Ipv4Addr::new(203, 0, 113, last)));
    let mine = server.saml.begin(from(2)).unwrap();
    server.clock.0.fetch_add(1, Ordering::SeqCst);
    for _ in 0..2_000 {
        server.saml.begin(from(1)).unwrap();
    }
    let answer = base64::encode(kept("good").as_bytes());
    assert!(server.saml.finish(&mine.state, &answer).is_ok());
}
