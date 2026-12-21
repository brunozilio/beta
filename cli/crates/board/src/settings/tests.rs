use super::{JQL, jira_from, keep_query, load, zephyr_from};
use crate::machine::Programs;
use crate::testing::{Scratch, parsed, programs};

#[test]
fn the_connector_kept_by_the_program_gives_the_credentials() {
    let settings = parsed(
        r#"{"connectors":[{"name":"jira","url":"https://jira.test/","user":"U","token":"T","auth":"kept"},{"name":"zephyr","url":"https://z.test","token":"Z","auth":"kept"}]}"#,
    );
    let grants = parsed(r#"{"jira":{"U":"me@test","T":"secret"},"zephyr":{"Z":"z"}}"#);
    let jira = jira_from(&programs(), &settings, &grants).unwrap();
    assert_eq!(
        (jira.url.as_str(), jira.user.as_str()),
        ("https://jira.test", "me@test")
    );
    assert_eq!(
        zephyr_from(&programs(), &settings, &grants).unwrap().token,
        "z"
    );
    assert_eq!(jira_from(&programs(), &settings, &parsed("{}")), None);
}

#[test]
fn the_atlassian_connector_comes_first_and_variables_before_any() {
    let settings = parsed(
        r#"{"connectors":[{"name":"jira","url":"https://old"},{"name":"atlassian","url":"https://new","user":"U","token":"T","routes":{"/wiki":"https://wiki/"}}]}"#,
    );
    let variable = |name: &str, value: &str| (name.to_string(), value.to_string());
    let held = Programs::new(vec![variable("U", "u"), variable("T", "t")]);
    let jira = jira_from(&held, &settings, &parsed("{}")).unwrap();
    assert_eq!(jira.wiki.as_deref(), Some("https://wiki"));
    let named = Programs::new(vec![
        variable("JIRA_URL", "https://env/"),
        variable("JIRA_USER", "u"),
        variable("JIRA_TOKEN", "t"),
    ]);
    assert_eq!(
        jira_from(&named, &settings, &parsed("{}")).unwrap().url,
        "https://env"
    );
}

#[test]
fn models_come_from_the_settings_once_each_and_the_query_is_kept() {
    let home = Scratch::new("settings");
    home.write(
        "config.json",
        r#"{"model":"a","small_model":"b","large_model":"a"}"#,
    );
    let settings = load(&programs(), &home.0, &home.0);
    assert_eq!(settings.models, ["a", "b"]);
    assert_eq!(
        (settings.effort.as_str(), settings.jql.as_str()),
        (sdk::settings::DEFAULT_EFFORT, JQL)
    );
    keep_query(&home.0, " project = A ").unwrap();
    assert_eq!(load(&programs(), &home.0, &home.0).jql, "project = A");
}
