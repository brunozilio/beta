use super::connector;
use json::Value;

const KEY: &str = "environment";
const PASSED: [&str; 23] = [
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LC_*",
    "TERM",
    "TMPDIR",
    "TZ",
    "SSH_AUTH_SOCK",
    "JAVA_HOME",
    "MAVEN_HOME",
    "MAVEN_OPTS",
    "GRADLE_USER_HOME",
    "VIRTUAL_ENV",
    "PYENV_ROOT",
    "NVM_DIR",
    "NODE_EXTRA_CA_CERTS",
    "AWS_PROFILE",
    "AWS_REGION",
    "AWS_DEFAULT_REGION",
    "GH_HOST",
];
const PROXIES: [&str; 8] = [
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "ALL_PROXY",
    "http_proxy",
    "https_proxy",
    "no_proxy",
    "all_proxy",
];

#[derive(Debug)]
pub struct Passed {
    pub variables: Vec<(String, String)>,
    pub held: Vec<String>,
}

pub fn passed(
    config: &Value,
    withheld: &[&str],
    variables: Vec<(String, String)>,
) -> Result<Passed, String> {
    let added = added(config)?;
    let listed = config.get("connectors").and_then(Value::as_array);
    let telemetry = config.get("telemetry").into_iter();
    let entries = listed.unwrap_or_default().iter().chain(telemetry);
    let mut secrets: Vec<String> = entries.flat_map(connector::variables).collect();
    secrets.extend(withheld.iter().map(|name| name.to_string()));
    let allowed = |name: &str| {
        let mut patterns = PASSED
            .iter()
            .chain(PROXIES.iter())
            .copied()
            .chain(added.iter().map(String::as_str));
        patterns.any(|pattern| matches(pattern, name))
            && !secrets.iter().any(|secret| secret == name)
    };
    let held = |name: &str, value: &str| {
        PROXIES.contains(&name) && signed_in(value) && !added.iter().any(|each| each == name)
    };
    let mut passed = Passed {
        variables: Vec::new(),
        held: Vec::new(),
    };
    for (name, value) in variables.into_iter().filter(|(name, _)| allowed(name)) {
        if held(&name, &value) {
            passed.held.push(name);
        } else {
            passed.variables.push((name, value));
        }
    }
    Ok(passed)
}

fn signed_in(address: &str) -> bool {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    authority.contains('@')
}

fn matches(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix),
        None => name == pattern,
    }
}

fn added(config: &Value) -> Result<Vec<String>, String> {
    let listed = match config.get(KEY) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(listed)) => listed,
        Some(_) => {
            return Err(format!(
                "the `{KEY}` setting must be a list of variable names; fix it or remove it"
            ));
        }
    };
    let named = |each: &Value| {
        let name = each.as_str().unwrap_or_default();
        let bare = name.strip_suffix('*').unwrap_or(name);
        let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
        if !bare.is_empty() && bare.chars().all(plain) {
            Ok(name.to_string())
        } else {
            Err(format!(
                "the `{KEY}` setting lists `{name}`; give a variable name such as MAVEN_OPTS or a prefix such as LC_*"
            ))
        }
    };
    listed.iter().map(named).collect()
}

#[cfg(test)]
mod tests {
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
}
