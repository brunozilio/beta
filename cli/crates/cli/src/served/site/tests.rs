use super::{ADDRESS, published, settings};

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
