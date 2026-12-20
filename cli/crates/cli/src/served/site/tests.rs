use super::{ADDRESS, projects, published, settings};
use std::path::Path;

fn read(text: &str) -> (String, Option<String>) {
    let found = settings(&json::parse(text).unwrap());
    (found.address, found.url)
}

#[test]
fn the_web_listens_only_on_this_computer_until_the_settings_say_otherwise() {
    assert_eq!(read("{}"), (ADDRESS.to_string(), None));
    assert!(ADDRESS.starts_with("127.0.0.1:"));
    let given = r#"{"server":{"address":"0.0.0.0:80","url":"https://agents.acme.com/"}}"#;
    let url = Some("https://agents.acme.com".to_string());
    assert_eq!(read(given), ("0.0.0.0:80".to_string(), url));
    assert_eq!(read(r#"{"server":{"address":" ","url":""}}"#).1, None);
}

#[test]
fn a_company_server_keeps_each_person_s_sessions_private_unless_told_otherwise() {
    let team = |text: &str| settings(&json::parse(text).unwrap()).team;
    assert!(!team(r#"{"server":{}}"#).private);
    assert!(team(r#"{"server":{"sso":{}}}"#).private);
    assert!(!team(r#"{"server":{"sso":{},"sessions":"all"}}"#).private);
    let given = team(r#"{"server":{"sessions":"own","folders":["/srv/a","/srv/b"]}}"#);
    assert!(given.private);
    assert_eq!(given.folders, ["/srv/a", "/srv/b"]);
}

#[test]
fn the_address_people_open_is_set_without_losing_the_rest() {
    let user = json::parse(r#"{"model":"m","server":{"folders":["/a"],"url":"https://old"}}"#);
    let set = published(user.unwrap(), "https://new.acme.com");
    let wanted = r#"{"model":"m","server":{"folders":["/a"],"url":"https://new.acme.com"}}"#;
    assert_eq!(set.to_json(), wanted);
    let fresh = published(json::Value::Null, "https://a.b");
    assert_eq!(fresh.to_json(), r#"{"server":{"url":"https://a.b"}}"#);
}

#[test]
fn the_server_s_default_folder_never_holds_the_program_s_own_one() {
    let base = std::env::temp_dir().join(format!("served-projects-{}", std::process::id()));
    let home = base.join(sys::brand::home());
    let made = projects(&home, Some(base.to_string_lossy().into_owned())).unwrap();
    assert_eq!(Path::new(&made), base.join("projects"));
    assert!(Path::new(&made).is_dir());
    assert!(!home.starts_with(&made));
    let alone = projects(&home, None).unwrap();
    assert_eq!(Path::new(&alone), base.join("projects"));
    let inside = base.join("projects").join(sys::brand::home());
    let refused = projects(&inside, Some(base.to_string_lossy().into_owned()));
    assert!(refused.is_err_and(|reason| reason.contains("server.folders")));
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_directory_turned_on_after_the_daemon_started_holds_at_the_door() {
    let home = std::env::temp_dir().join(format!("cli-served-scim-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let served = super::Served::new(&home.to_string_lossy());
    let entry = served
        .door
        .admit(access::Admitted {
            principal: access::Principal {
                id: "sso:42".to_string(),
                name: "ana@acme.com".to_string(),
                role: access::Role::Operator,
            },
            lasts: std::time::Duration::from_secs(60),
        })
        .unwrap();
    assert!(served.door.inside(&entry).is_some());
    let user = json::parse(r#"{"server":{"scim":"CLI_SERVED_SCIM_NEVER_SET"}}"#).unwrap();
    assert!(served.provisioned(&user).is_err());
    assert!(served.door.inside(&entry).is_none());
    let _ = std::fs::remove_dir_all(&home);
}
