use super::lends;
use crate::accounts::variable;
use crate::people::Person;
use crate::testing::{Scratch, parsed};
use access::Role;
use json::Value;

fn person(role: Role) -> Person {
    Person {
        id: "ana".to_string(),
        name: "Ana".to_string(),
        role,
        alone: false,
    }
}

fn found(all: &[(String, String)], name: &str) -> Option<String> {
    let mut named = all.iter().filter(|(each, _)| each == name);
    named.next_back().map(|(_, value)| value.clone())
}

#[test]
fn a_session_runs_with_the_accounts_of_whoever_opens_it() {
    let home = Scratch::new("lends");
    home.write("config.json", r#"{"sandbox":"docker"}"#);
    let all = lends(&home.0, Vec::new(), &person(Role::Operator)).unwrap();
    let told = parsed(&found(&all, &variable()).unwrap());
    assert_eq!(told.get("id").and_then(Value::as_str), Some("ana"));
    assert_eq!(told.get("providers"), Some(&Value::Bool(true)));
    assert!(found(&all, "GH_CONFIG_DIR").is_none());
    assert_eq!(
        lends(&home.0, Vec::new(), &person(Role::Owner)),
        Ok(Vec::new())
    );
}

#[test]
fn a_session_never_gets_the_servers_github_when_nothing_is_shared() {
    let home = Scratch::new("unlent");
    home.write("board/permissions.json", r#"{"tools":true}"#);
    let given = vec![("GH_TOKEN".to_string(), "server".to_string())];
    let all = lends(&home.0, given, &person(Role::Operator)).unwrap();
    assert_eq!(found(&all, "GH_TOKEN").as_deref(), Some(""));
    home.write("board/permissions.json", "{");
    assert!(lends(&home.0, Vec::new(), &person(Role::Operator)).is_err());
}
