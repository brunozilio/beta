use super::{ADDRESS, settings};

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
