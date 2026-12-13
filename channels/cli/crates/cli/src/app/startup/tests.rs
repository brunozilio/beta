use super::proxy_note;
use crate::app::workspace::environment;
use sdk::ports::{Shell, Store};
use testkit::Shelf;

fn config(store: &Shelf) -> json::Value {
    store.config().unwrap().unwrap_or(json::Value::Null)
}

#[test]
fn a_connector_token_never_reaches_a_command_and_an_allowed_variable_does() {
    let store = Shelf::default();
    store.configure(
        r#"{"environment":["JIRA_TOKEN","MAVEN_OPTS"],
            "connectors":[{"name":"jira","url":"https://jira.test","token":"JIRA_TOKEN"}]}"#,
    );
    let variables = vec![
        ("JIRA_TOKEN".to_string(), "s3cret".to_string()),
        ("MAVEN_OPTS".to_string(), "-Xmx1g".to_string()),
    ];
    let passed = environment(&config(&store), &[], variables).unwrap();
    let shell = local::shell::Shell::new(passed.variables);
    let folder = std::env::temp_dir().to_string_lossy().into_owned();
    let out = shell.run("env", &folder, 5000).unwrap();
    assert!(out.text.contains("MAVEN_OPTS=-Xmx1g"));
    assert!(!out.text.contains("s3cret") && !out.text.contains("JIRA_TOKEN"));
}

#[test]
fn without_a_configuration_only_the_defaults_pass() {
    let variables = vec![
        ("PATH".to_string(), "/bin".to_string()),
        ("BETA_HOME".to_string(), "/tmp/beta".to_string()),
    ];
    let passed = environment(&json::Value::Null, &[], variables).unwrap();
    assert_eq!(
        passed.variables,
        vec![("PATH".to_string(), "/bin".to_string())]
    );
}

#[test]
fn a_proxy_with_a_password_is_named_once_without_its_value() {
    let store = Shelf::default();
    let variables = vec![
        (
            "HTTPS_PROXY".to_string(),
            "http://bruno:s3cret@proxy.corp:8080".to_string(),
        ),
        ("NO_PROXY".to_string(), "localhost".to_string()),
    ];
    let passed = environment(&config(&store), &[], variables).unwrap();
    assert_eq!(
        passed.variables,
        vec![("NO_PROXY".to_string(), "localhost".to_string())]
    );
    let note = proxy_note(&passed.held, "/home/bruno/settings").unwrap();
    assert!(note.starts_with("commands start without HTTPS_PROXY because its address"));
    assert!(note.ends_with(
        "list \"HTTPS_PROXY\" under \"environment\" in /home/bruno/settings/config.json to pass it"
    ));
    assert!(!note.contains("s3cret"));
    assert_eq!(proxy_note(&[], "/home/bruno/settings"), None);
}
