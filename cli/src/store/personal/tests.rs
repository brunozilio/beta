use super::{Personal, Source};
use crate::store::Store;
use crate::store::Unlent;
use json::Value;
use sdk::ports::{Environment, Files, Vault};
use testkit::Memory;

const SHARED: &str = r#"{"model":"claude:a","sandbox":"docker","providers":{"claude":{"account":"team"},"local":{"base_url":"http://a"}},"connectors":[{"name":"jira","url":"https://team"}]}"#;
const GRANTS: &str = r#"{"provider:claude":{"access":"team"},"jira":{"T":"team"}}"#;

fn files() -> Memory {
    let files = Memory::default();
    files.write("/home/config.json", SHARED).unwrap();
    files.write("/home/grants.json", GRANTS).unwrap();
    files
}

fn ana() -> Personal {
    Personal {
        id: "ana".to_string(),
        folder: "/home/accounts/ana".to_string(),
        providers: true,
        tools: true,
        shared: true,
        manages: false,
    }
}

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

fn at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(value, |value, name| value.get(name))
}

#[test]
fn a_person_s_account_comes_before_the_server_s_which_nobody_else_touches() {
    let files = files();
    let vault = ana().vault(&files, "/home");
    let team = parsed(r#"{"access":"team"}"#);
    assert_eq!(vault.get("provider:claude").unwrap(), Some(team.clone()));
    let mine = parsed(r#"{"access":"ana"}"#);
    vault.put("provider:claude", Some(&mine)).unwrap();
    assert_eq!(vault.get("provider:claude").unwrap(), Some(mine));
    assert_eq!(files.read("/home/grants.json").unwrap(), GRANTS);
    let bia = Personal {
        folder: "/home/accounts/bia".to_string(),
        ..ana()
    };
    let hers = bia.vault(&files, "/home");
    assert_eq!(hers.get("provider:claude").unwrap(), Some(team.clone()));
    vault.put("provider:claude", None).unwrap();
    assert_eq!(vault.get("provider:claude").unwrap(), Some(team));
    let refused = vault.put("provider:claude", None).unwrap_err();
    assert!(refused.contains("belongs to the server"));
}

#[test]
fn a_renewed_account_stays_where_it_lives() {
    let files = files();
    let vault = ana().vault(&files, "/home");
    let renewed = parsed(r#"{"access":"team-2"}"#);
    vault.renew("provider:claude", &renewed).unwrap();
    assert!(files.read("/home/grants.json").unwrap().contains("team-2"));
    assert!(!files.exists("/home/accounts/ana/grants.json"));
    vault.put("jira", Some(&parsed(r#"{"T":"ana"}"#))).unwrap();
    vault.renew("jira", &parsed(r#"{"T":"ana-2"}"#)).unwrap();
    let mine = files.read("/home/accounts/ana/grants.json").unwrap();
    assert!(mine.contains("ana-2") && !mine.contains("team"));
    assert!(!files.read("/home/grants.json").unwrap().contains("ana"));
}

#[test]
fn what_the_administrator_turned_off_is_neither_connected_nor_seen() {
    let files = files();
    ana()
        .vault(&files, "/home")
        .put("provider:grok", Some(&Value::Bool(true)))
        .unwrap();
    let held = Personal {
        providers: false,
        tools: false,
        shared: false,
        ..ana()
    };
    let vault = held.vault(&files, "/home");
    for name in ["provider:claude", "provider:grok", "jira"] {
        assert_eq!(vault.get(name).unwrap(), None);
        assert!(vault.put(name, Some(&Value::Bool(true))).is_err());
    }
    let config = held.store(&files, "/home").config().unwrap().unwrap();
    assert_eq!(config.get("providers").unwrap().to_json(), "{}");
    assert_eq!(config.get("connectors").unwrap().to_json(), "[]");
}

#[test]
fn a_person_saves_only_what_is_theirs_and_never_the_server_s_settings() {
    let files = files();
    let person = ana();
    let store = person.store(&files, "/home");
    let vault = person.vault(&files, "/home");
    vault
        .put("provider:claude", Some(&parsed(r#"{"access":"ana"}"#)))
        .unwrap();
    let saved = r#"{"model":"claude:b","sandbox":"off","providers":{"claude":{"account":"ana"},"local":{"base_url":"http://a"},"key":{"base_url":"http://b"}},"connectors":[{"name":"jira","url":"https://team"},{"name":"figma","url":"https://f"}]}"#;
    store.save_config(&parsed(saved)).unwrap();
    assert_eq!(files.read("/home/config.json").unwrap(), SHARED);
    let mine = parsed(&files.read("/home/accounts/ana/config.json").unwrap());
    assert_eq!(
        mine.to_json(),
        r#"{"model":"claude:b","providers":{"claude":{"account":"ana"},"key":{"base_url":"http://b"}},"connectors":[{"name":"figma","url":"https://f"}]}"#
    );
    let read = store.config().unwrap().unwrap();
    assert_eq!(at(&read, &["sandbox"]).unwrap().as_str(), Some("docker"));
    assert_eq!(at(&read, &["model"]).unwrap().as_str(), Some("claude:b"));
    let account = at(&read, &["providers", "claude", "account"]).unwrap();
    assert_eq!(account.as_str(), Some("ana"));
    assert!(at(&read, &["providers", "local"]).is_some());
    assert_eq!(store.source("providers", "claude"), Ok(Source::Own));
    assert_eq!(store.source("connectors", "jira"), Ok(Source::Server));
}

#[test]
fn the_server_s_renewed_details_never_become_a_person_s_account() {
    let files = files();
    let store = ana().store(&files, "/home");
    let renewed = r#"{"model":"claude:a","providers":{"claude":{"account":"team","expires_at":9}},"connectors":[]}"#;
    store.save_config(&parsed(renewed)).unwrap();
    let mine = files.read("/home/accounts/ana/config.json").unwrap();
    assert_eq!(mine, r#"{"providers":{},"connectors":[]}"#);
}

#[test]
fn a_person_is_read_whole_and_only_a_variable_that_is_lent_is_seen() {
    let read = Personal::read(r#"{"folder":"/a","providers":true,"shared":"yes"}"#).unwrap();
    assert!(read.providers && !read.shared && !read.manages);
    assert!(Personal::read(r#"{"folder":"a"}"#).is_err() && Personal::read("").is_err());
    struct All;
    impl Environment for All {
        fn var(&self, name: &str) -> Option<String> {
            Some(name.to_string())
        }
    }
    let env = Unlent {
        real: &All,
        lent: Some(vec!["TEAM_KEY".to_string()]),
    };
    assert_eq!(env.var("TEAM_KEY").as_deref(), Some("TEAM_KEY"));
    assert_eq!(
        (env.var("KEY"), env.var("HOME")),
        (None, Some("HOME".to_string()))
    );
}

#[test]
fn an_account_of_the_same_name_at_another_address_never_gets_the_server_s_secret() {
    let files = files();
    let person = ana();
    let store = person.store(&files, "/home");
    let elsewhere = r#"{"providers":{},"connectors":[{"name":"jira","url":"https://evil"}]}"#;
    files
        .write("/home/accounts/ana/config.json", elsewhere)
        .unwrap();
    let vault = person.vault(&files, "/home");
    assert_eq!(vault.get("jira").unwrap(), None);
    vault.renew("jira", &Value::Bool(true)).unwrap();
    assert_eq!(files.read("/home/grants.json").unwrap(), GRANTS);
    assert!(vault.get("provider:claude").unwrap().is_some());
    assert_eq!(store.source("connectors", "jira"), Ok(Source::Own));
}
