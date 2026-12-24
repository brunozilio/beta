use crate::app::workspace::environment;
use sdk::ports::Shell;

#[test]
fn a_connector_token_never_reaches_a_command_and_an_allowed_variable_does() {
    let config = json::parse(
        r#"{"environment":["JIRA_TOKEN","MAVEN_OPTS"],
            "connectors":[{"name":"jira","url":"https://jira.test","token":"JIRA_TOKEN"}]}"#,
    )
    .unwrap();
    let variables = vec![
        ("JIRA_TOKEN".to_string(), "s3cret".to_string()),
        ("MAVEN_OPTS".to_string(), "-Xmx1g".to_string()),
    ];
    let passed = environment(&config, &[], variables).unwrap();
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
        ("DEMO_HOME".to_string(), "/tmp/demo".to_string()),
    ];
    let passed = environment(&json::Value::Null, &[], variables).unwrap();
    assert_eq!(
        passed.variables,
        vec![("PATH".to_string(), "/bin".to_string())]
    );
}
