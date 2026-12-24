use super::super::company::{self, Reach};
use super::super::kept;
use super::Idp;
use board::Company;
use json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const ANSWERS: &str = include_str!("../../../../saml/src/sign_on/answers.txt");
const URL: &str = "https://agents.acme.com";

fn metadata() -> &'static str {
    let mark = "=== metadata\n";
    let start = ANSWERS.find(mark).unwrap() + mark.len();
    let rest = &ANSWERS[start..];
    &rest[..rest.find("\n=== ").unwrap()]
}

fn home(name: &str, config: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("cli-idp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("config.json"), config).unwrap();
    home
}

fn idp(home: &Path) -> Idp {
    Idp::new(home, Arc::new(testkit::Fixed))
}

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

fn written(home: &Path) -> Value {
    parsed(&std::fs::read_to_string(home.join("config.json")).unwrap())
}

fn text<'a>(value: &'a Value, path: &[&str]) -> &'a str {
    let found = path.iter().try_fold(value, |value, name| value.get(name));
    found.and_then(Value::as_str).unwrap_or_default()
}

fn read_back(home: &Path) -> Result<bool, String> {
    let user = written(home);
    let secret = |name: &str| kept::secret(home, name);
    let reach = Reach {
        secret: &secret,
        noted: Arc::new(|_| {}),
    };
    let url = text(&user, &["server", "url"]);
    Ok(company::sign_on(&user, Some(url), reach)?.is_some())
}

const OIDC: &str = r#"{"kind":"oidc","issuer":"https://id.acme.com/","client":"agents","secret":"the-client-secret","roles":[{"group":"devs","role":"operator"},{"group":"leads","role":"admin"}],"everyone":"viewer"}"#;

#[test]
fn an_openid_sign_in_is_written_for_the_program_and_its_secret_kept_apart() {
    let config = format!(r#"{{"model":"m","server":{{"url":"{URL}","folders":["/srv"]}}}}"#);
    let home = home("oidc", &config);
    let idp = idp(&home);
    let told = idp.change(&parsed(OIDC)).unwrap();
    let user = written(&home);
    let secret = sys::brand::variable("SSO_SECRET");
    assert_eq!(text(&user, &["server", "sso", "secret"]), secret);
    assert_eq!(text(&user, &["server", "sso", "roles", "leads"]), "admin");
    assert_eq!(text(&user, &["model"]), "m");
    assert!(user.get("server").unwrap().get("folders").is_some());
    assert_eq!(
        kept::kept(&home, &secret).as_deref(),
        Some("the-client-secret")
    );
    assert_eq!(read_back(&home), Ok(true));
    let given = user.get("server").unwrap().get("sso").unwrap();
    let settings = sso::Settings::read(given, &|name| kept::secret(&home, name)).unwrap();
    assert_eq!(settings.secret, "the-client-secret");
    for shown in [told, idp.read().unwrap()] {
        assert!(!shown.to_json().contains("the-client-secret"));
        assert_eq!(text(&shown, &["secretFrom"]), "kept");
        assert_eq!(
            text(&shown, &["places", "back"]),
            format!("{URL}/api/sso/back")
        );
        assert_eq!(shown.get("restart"), Some(&Value::Bool(true)));
    }
    assert!(
        !std::fs::read_to_string(home.join("config.json"))
            .unwrap()
            .contains("the-client-secret")
    );
    let fresh = Idp::new(&home, Arc::new(testkit::Fixed)).read().unwrap();
    assert_eq!(fresh.get("restart"), Some(&Value::Bool(false)));
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_change_the_program_would_refuse_at_start_is_refused_and_nothing_is_written() {
    let config = format!(r#"{{"server":{{"url":"{URL}"}}}}"#);
    let home = home("refused", &config);
    let idp = idp(&home);
    let refused = |body: &str| idp.change(&parsed(body)).unwrap_err();
    assert!(
        refused(
            r#"{"kind":"oidc","issuer":"http://id.acme.com","client":"a","everyone":"viewer"}"#
        )
        .contains("https://")
    );
    assert!(
        refused(r#"{"kind":"oidc","issuer":"https://id.acme.com","everyone":"viewer"}"#)
            .contains("client is missing")
    );
    assert!(
        refused(r#"{"kind":"oidc","issuer":"https://id.acme.com","client":"a"}"#)
            .contains("lets nobody in")
    );
    assert!(
        refused(
            r#"{"kind":"saml","metadata":"https://id/m","roles":[{"group":"x","role":"owner"}]}"#
        )
        .contains("not a role")
    );
    assert!(
        refused(r#"{"kind":"saml","metadata":"m.xml","everyone":"viewer"}"#).contains("whole path")
    );
    assert!(refused(r#"{"kind":"saml","metadata":"/m","roles":[{"group":"x","role":"viewer"},{"group":"x","role":"admin"}]}"#).contains("twice"));
    assert!(refused(r#"{"kind":"ldap"}"#).contains("kind"));
    assert!(refused(r#"{"kind":"oidc","issuer":"https://a","client":"a","everyone":"viewer","secret":"two\nlines"}"#).contains("one line"));
    assert_eq!(written(&home).to_json(), config);
    assert!(!home.join("grants.json").exists());
    let alone = self::home("alone", "{}");
    let refused = Idp::new(&alone, Arc::new(testkit::Fixed))
        .change(&parsed(OIDC))
        .unwrap_err();
    assert!(refused.contains("server.url"));
    std::fs::remove_dir_all(&home).unwrap();
    std::fs::remove_dir_all(&alone).unwrap();
}

#[test]
fn a_saml_sign_in_is_tested_against_the_company_s_metadata_without_saving() {
    let config = format!(r#"{{"server":{{"url":"{URL}"}}}}"#);
    let home = home("saml", &config);
    let file = home.join("idp.xml");
    std::fs::write(&file, metadata()).unwrap();
    let body = format!(
        r#"{{"kind":"saml","metadata":"{}","groups":"memberOf","everyone":"viewer"}}"#,
        file.display()
    );
    let idp = idp(&home);
    let tested = idp.test(&parsed(&body)).unwrap();
    assert_eq!(text(&tested, &["reached"]), "id.acme.com");
    assert_eq!(written(&home).to_json(), config);
    let missing = body.replace("idp.xml", "gone.xml");
    assert!(
        idp.test(&parsed(&missing))
            .unwrap_err()
            .contains("gone.xml")
    );
    idp.change(&parsed(&body)).unwrap();
    let user = written(&home);
    assert_eq!(
        text(&user, &["server", "sso", "saml", "groups"]),
        "memberOf"
    );
    let settings = saml::Settings::read(user.get("server").unwrap().get("sso").unwrap()).unwrap();
    assert_eq!(settings.metadata, file.display().to_string());
    assert_eq!(read_back(&home), Ok(true));
    let shown = idp.read().unwrap();
    assert_eq!(text(&shown, &["kind"]), "saml");
    assert_eq!(
        text(&shown, &["places", "saml"]),
        format!("{URL}/api/sso/saml")
    );
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn the_directory_token_is_made_shown_once_rotated_and_forgotten_when_turned_off() {
    let config = format!(r#"{{"server":{{"url":"{URL}"}}}}"#);
    let home = home("scim", &config);
    let idp = idp(&home);
    let made = idp
        .change(&parsed(r#"{"kind":"none","directory":true}"#))
        .unwrap();
    let token = text(&made, &["token"]).to_string();
    assert_eq!(token.len(), 43);
    let name = sys::brand::variable("SCIM_TOKEN");
    assert_eq!(text(&written(&home), &["server", "scim"]), name);
    assert_eq!(kept::kept(&home, &name), Some(token.clone()));
    let shown = idp.read().unwrap();
    assert!(!shown.to_json().contains(&token));
    assert_eq!(text(&shown, &["directory", "tokenFrom"]), "kept");
    let again = idp.change(&parsed(r#"{"directory":true}"#)).unwrap();
    assert!(again.get("token").is_none());
    let rotated = idp.token().unwrap();
    assert_eq!(text(&rotated, &["token"]).len(), 43);
    idp.change(&parsed(r#"{"directory":false}"#)).unwrap();
    assert!(written(&home).get("server").unwrap().get("scim").is_none());
    assert_eq!(kept::kept(&home, &name), None);
    assert!(idp.token().unwrap_err().contains("directory on"));
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn removing_the_sign_in_forgets_its_secret_and_keeps_the_rest_of_the_server() {
    let config = format!(r#"{{"server":{{"url":"{URL}","address":"0.0.0.0:80"}}}}"#);
    let home = home("none", &config);
    let idp = idp(&home);
    idp.change(&parsed(OIDC)).unwrap();
    let kept_secret =
        r#"{"kind":"oidc","issuer":"https://id.acme.com","client":"agents","everyone":"viewer"}"#;
    idp.change(&parsed(kept_secret)).unwrap();
    assert_eq!(text(&idp.read().unwrap(), &["secretFrom"]), "kept");
    idp.change(&parsed(r#"{"kind":"none"}"#)).unwrap();
    let user = written(&home);
    assert!(user.get("server").unwrap().get("sso").is_none());
    assert_eq!(text(&user, &["server", "address"]), "0.0.0.0:80");
    assert_eq!(kept::kept(&home, &sys::brand::variable("SSO_SECRET")), None);
    assert_eq!(text(&idp.read().unwrap(), &["kind"]), "none");
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_refused_test_names_its_reason_once_and_reads_whole_in_the_page_language() {
    let config = format!(r#"{{"server":{{"url":"{URL}"}}}}"#);
    let home = home("reasons", &config);
    let idp = idp(&home);
    let tried = |body: &str| idp.test(&parsed(body)).unwrap_err();
    let nobody = tried(r#"{"kind":"oidc","issuer":"https://id.acme.com","client":"a"}"#);
    let missing = home.join("gone.xml").to_string_lossy().into_owned();
    let body = format!(r#"{{"kind":"saml","metadata":"{missing}","everyone":"viewer"}}"#);
    let unread = tried(&body);
    assert_eq!(unread.matches(&missing).count(), 1, "{unread}");
    for (english, portuguese) in [
        (nobody, "server.sso não deixa ninguém entrar"),
        (unread, "não é possível ler o arquivo"),
    ] {
        let said = words::translate_in("pt", &english);
        assert!(said.starts_with(portuguese), "{said}");
    }
}

#[test]
fn the_address_people_open_is_set_alone_and_only_a_plain_https_one() {
    let home = home("address", r#"{"server":{"folders":["/srv"]}}"#);
    let idp = idp(&home);
    for bad in [
        "http://a.com",
        "https://",
        "https://a.com/x",
        "https://a b",
        "a.com",
    ] {
        assert!(
            idp.change(&parsed(&format!(r#"{{"url":"{bad}"}}"#)))
                .is_err(),
            "{bad}"
        );
    }
    let told = idp
        .change(&parsed(r#"{"url":"https://tasks.acme.com/"}"#))
        .unwrap();
    assert_eq!(text(&told, &["url"]), "https://tasks.acme.com");
    assert_eq!(told.get("restart"), Some(&Value::Bool(true)));
    let kept = written(&home);
    assert_eq!(text(&kept, &["server", "url"]), "https://tasks.acme.com");
    assert!(kept.to_json().contains(r#""folders":["/srv"]"#));
    let _ = std::fs::remove_dir_all(&home);
}
