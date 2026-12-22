use super::{Documents, found, place, registered, safe};
use json::Value;

fn read(text: &str) -> Value {
    json::parse(text).unwrap()
}

struct One(&'static str);

impl Documents for One {
    fn read(&self, _: &str) -> Result<String, String> {
        Ok(self.0.to_string())
    }
}

#[test]
fn only_https_this_computer_and_an_app_of_its_own_get_the_code_back() {
    for fine in [
        "https://a.test/cb",
        "http://127.0.0.1:81/cb",
        "http://localhost/cb",
        "http://[::1]:9/cb",
        "cursor://anysphere/cb",
    ] {
        assert!(safe(fine), "{fine}");
    }
    for bad in [
        "http://a.test/cb",
        "http://localhost.evil.test/",
        "http://127.0.0.1@evil.test/",
        "javascript:alert(1)",
        "data:text/html,x",
        "https://a@b.test/",
        "https://a.test/#x",
        "https:///x",
    ] {
        assert!(!safe(bad), "{bad}");
    }
}

#[test]
fn a_client_registers_itself_and_nothing_is_kept_for_it() {
    let told = read(r#"{"client_name":"Claude Code","redirect_uris":["http://localhost:5/cb"]}"#);
    let client = registered(&told).unwrap();
    let again = found(None, &client.id).unwrap();
    assert_eq!(again, client);
    assert!(again.takes("http://localhost:61000/cb"));
    assert!(!again.takes("http://localhost:61000/other"));
    assert!(!again.takes("https://evil.test/cb"));
    assert!(registered(&read(r#"{"redirect_uris":["http://evil.test/"]}"#)).is_err());
}

#[test]
fn a_client_with_a_document_is_the_one_the_document_names() {
    let id = "https://a.test/client.json";
    let good = One(
        r#"{"client_id":"https://a.test/client.json","client_name":"A","redirect_uris":["https://a.test/cb"]}"#,
    );
    assert_eq!(found(Some(&good), id).unwrap().name, "A");
    let other =
        One(r#"{"client_id":"https://b.test/c.json","redirect_uris":["https://a.test/cb"]}"#);
    assert!(found(Some(&other), id).is_err());
    assert!(found(Some(&good), "https://a.test").is_err());
    assert!(found(None, id).is_err());
}

#[test]
fn the_person_sees_where_the_code_goes() {
    assert_eq!(place("https://chat.test/cb?x=1"), "chat.test");
    assert_eq!(place("cursor://anysphere/cb"), "cursor");
}
