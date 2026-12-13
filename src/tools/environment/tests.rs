use super::passed;

fn given(names: &[&str]) -> Vec<(String, String)> {
    let pairs = names
        .iter()
        .map(|name| (name.to_string(), format!("{name}-value")));
    pairs.collect()
}

fn names(config: &str, withheld: &[&str], variables: &[&str]) -> Vec<String> {
    let config = json::parse(config).unwrap();
    let kept = passed(&config, withheld, given(variables)).unwrap();
    kept.variables.into_iter().map(|(name, _)| name).collect()
}

#[test]
fn only_the_default_variables_reach_a_command() {
    let kept = names(
        "{}",
        &[],
        &["PATH", "LC_ALL", "JAVA_HOME", "BETA_HOME", "SECRET"],
    );
    assert_eq!(kept, vec!["PATH", "LC_ALL", "JAVA_HOME"]);
}

#[test]
fn the_person_adds_variables_and_prefixes_in_the_user_configuration() {
    let config = r#"{"environment":["ORACLE_HOME","NPM_CONFIG_*"]}"#;
    let kept = names(
        config,
        &[],
        &["ORACLE_HOME", "NPM_CONFIG_REGISTRY", "NPM_TOKEN"],
    );
    assert_eq!(kept, vec!["ORACLE_HOME", "NPM_CONFIG_REGISTRY"]);
}

#[test]
fn a_connector_secret_never_reaches_a_command_even_when_allowed() {
    let config = r#"{"environment":["JIRA_*","FIGMA_KEY","MAVEN_OPTS"],
            "connectors":[{"name":"jira","url":"https://jira.test","token":"JIRA_TOKEN","user":"JIRA_USER"},
            {"name":"figma","url":"https://figma.test","headers":{"X-Figma-Token":"$FIGMA_KEY"}}]}"#;
    let variables = [
        "JIRA_TOKEN",
        "JIRA_USER",
        "JIRA_SITE",
        "FIGMA_KEY",
        "MAVEN_OPTS",
        "PATH",
    ];
    let kept = names(config, &["JIRA_SITE"], &variables);
    assert_eq!(kept, vec!["MAVEN_OPTS", "PATH"]);
}

#[test]
fn a_telemetry_header_secret_never_reaches_a_command_even_when_allowed() {
    let config = r#"{"environment":["DD_*"],
            "telemetry":{"endpoint":"http://localhost:4318","headers":{"dd-api-key":"$DD_API_KEY"}}}"#;
    let kept = names(config, &[], &["DD_API_KEY", "DD_SITE"]);
    assert_eq!(kept, vec!["DD_SITE"]);
}

#[test]
fn a_bad_list_says_what_to_write() {
    let wrong = |config: &str| {
        let config = json::parse(config).unwrap();
        passed(&config, &[], Vec::new()).unwrap_err()
    };
    assert!(wrong(r#"{"environment":"PATH"}"#).contains("must be a list"));
    assert!(wrong(r#"{"environment":["*"]}"#).contains("LC_*"));
    assert!(wrong(r#"{"environment":["A B"]}"#).contains("`A B`"));
    assert!(wrong(r#"{"environment":[3]}"#).contains("MAVEN_OPTS"));
}

fn proxied(config: &str, variables: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
    let config = json::parse(config).unwrap();
    let pairs = variables
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()));
    let kept = passed(&config, &[], pairs.collect()).unwrap();
    let names = kept.variables.into_iter().map(|(name, _)| name);
    (names.collect(), kept.held)
}

#[test]
fn a_plain_proxy_and_its_exceptions_reach_a_command_in_either_case() {
    let (kept, held) = proxied(
        "{}",
        &[
            ("HTTPS_PROXY", "http://proxy.corp:8080"),
            ("http_proxy", "proxy.corp:8080"),
            ("NO_PROXY", "localhost,.corp,10.0.0.0/8"),
            ("all_proxy", "socks5://proxy.corp:1080/"),
        ],
    );
    assert_eq!(
        kept,
        vec!["HTTPS_PROXY", "http_proxy", "NO_PROXY", "all_proxy"]
    );
    assert!(held.is_empty());
}

#[test]
fn a_proxy_that_carries_a_password_is_withheld_and_named() {
    let (kept, held) = proxied(
        r#"{"environment":["HTTP_*","https_*"]}"#,
        &[
            ("HTTPS_PROXY", "http://bruno:s3cret@proxy.corp:8080"),
            ("https_proxy", "token@proxy.corp:8080"),
            ("HTTP_PROXY", "http://proxy.corp:8080/@path"),
        ],
    );
    assert_eq!(kept, vec!["HTTP_PROXY"]);
    assert_eq!(held, vec!["HTTPS_PROXY", "https_proxy"]);
}

#[test]
fn a_proxy_with_a_password_passes_when_the_person_names_it() {
    let (kept, held) = proxied(
        r#"{"environment":["HTTPS_PROXY"]}"#,
        &[
            ("HTTPS_PROXY", "http://bruno:s3cret@proxy.corp:8080"),
            ("http_proxy", "http://bruno:s3cret@proxy.corp:8080"),
        ],
    );
    assert_eq!(kept, vec!["HTTPS_PROXY"]);
    assert_eq!(held, vec!["http_proxy"]);
}
