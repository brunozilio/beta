use crate::tools::connector::kept;
use crate::tools::connector::testing::{CONFIG, loaded, signed_tools};
use testkit::{Memory, Rig, Shelf, args};

#[test]
fn a_kept_entry_signs_with_what_was_typed_and_a_missing_value_says_to_connect_again() {
    let vault = Shelf::default();
    let typed = [("JIRA_USER", "bot@corp.test"), ("JIRA_TOKEN", "typed")];
    let typed: Vec<(String, String)> = typed
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    kept::keep(&vault, "jira", &typed).unwrap();
    let config = json::parse(
            r#"{"connectors":[
            {"name":"jira","url":"https://api.atlassian.com/ex/jira/a1","token":"JIRA_TOKEN","user":"JIRA_USER","auth":"kept"},
            {"name":"datadog","url":"https://api.datadoghq.com","token":"DD_API_KEY","header":"DD-API-KEY",
             "headers":{"DD-APPLICATION-KEY":"$DD_APP_KEY"},"auth":"kept"}]}"#,
        )
        .unwrap();
    let services = super::load(&config, &Memory::default(), &vault).unwrap();
    let basic = encoding::base64::encode(b"bot@corp.test:typed");
    let signed = vec![("Authorization".to_string(), format!("Basic {basic}"))];
    assert_eq!(services[0].headers, Ok(signed));
    let missing = services[1].headers.clone().unwrap_err();
    assert!(
        missing.contains("DD_APP_KEY") && missing.contains("/tools"),
        "{missing}"
    );
}

#[test]
fn each_service_is_signed_the_way_its_entry_says() {
    let services = loaded(CONFIG).unwrap();
    let header = |at: usize| services[at].headers.clone().unwrap();
    assert_eq!(services[0].url, "https://jira.test");
    assert_eq!(
        header(0),
        vec![("Authorization".into(), "Bearer s3cret".into())]
    );
    assert_eq!(
        header(1),
        vec![(
            "Authorization".into(),
            "Basic YW5hQGNvcnAudGVzdDpzM2NyZXQ=".into()
        )]
    );
    assert_eq!(header(2), vec![("X-Figma-Token".into(), "fig".into())]);
    assert!(header(3).is_empty());
    assert!(
        services[4]
            .headers
            .clone()
            .unwrap_err()
            .contains("ZEPHYR_TOKEN")
    );
}

#[test]
fn an_entry_names_every_variable_it_reads_its_secrets_from() {
    let entry = json::parse(
        r#"{"name":"vc","url":"https://v.test","token":"VC_KEY","user":"VC_ID",
            "headers":{"X-Team":"core","X-Key":"$VC_HEADER"}}"#,
    )
    .unwrap();
    assert_eq!(
        super::variables(&entry),
        vec!["VC_KEY", "VC_ID", "VC_HEADER"]
    );
    let open = json::parse(r#"{"name":"open","url":"http://localhost:1"}"#).unwrap();
    assert!(super::variables(&open).is_empty());
}

#[test]
fn a_bad_entry_is_refused_at_the_start_with_what_to_fix() {
    let plain = loaded(r#"{"connectors":[{"name":"jira","url":"http://jira.test"}]}"#);
    assert!(plain.unwrap_err().contains("must start with https://"));
    let name = loaded(r#"{"connectors":[{"name":"My Jira","url":"https://jira.test"}]}"#);
    assert!(name.unwrap_err().contains("lower-case"));
    assert!(
        loaded(r#"{"connectors":{}}"#)
            .unwrap_err()
            .contains("must be a list")
    );
}

#[test]
fn extra_headers_are_sent_from_text_or_a_variable_and_replace_the_default_of_the_same_name() {
    let rig = Rig::new().http_says(200, "{}");
    let input = args(r#"{"service":"github","path":"/user"}"#);
    signed_tools()[0].run(&rig.ctx(), &input).unwrap();
    let calls = rig.http.calls.lock().unwrap();
    let sent = &calls[0].1;
    assert!(sent.contains(&("Authorization".into(), "Bearer s3cret".into())));
    assert!(sent.contains(&("X-Second".into(), "ana@corp.test".into())));
    let accepts: Vec<_> = sent.iter().filter(|(name, _)| name == "Accept").collect();
    assert_eq!(
        accepts,
        [&(
            "Accept".to_string(),
            "application/vnd.github+json".to_string()
        )]
    );
    let missing = r#"{"connectors":[{"name":"a","url":"https://a.test","headers":{"X":"$NOPE"}}]}"#;
    assert!(
        loaded(missing).unwrap()[0]
            .headers
            .clone()
            .unwrap_err()
            .contains("NOPE")
    );
}

#[test]
fn routes_send_a_path_prefix_elsewhere_and_a_bad_one_says_what_to_fix() {
    let config = r#"{"connectors":[{"name":"atlassian","url":"https://api.atlassian.com/ex/jira/a1",
        "routes":{"/wiki/":"https://api.atlassian.com/ex/confluence/a1/"}}]}"#;
    let services = loaded(config).unwrap();
    assert_eq!(
        services[0].routes,
        vec![(
            "/wiki".to_string(),
            "https://api.atlassian.com/ex/confluence/a1".to_string()
        )]
    );
    let refused = |routes: &str| {
        let config = format!(
            r#"{{"connectors":[{{"name":"a","url":"https://a.test","routes":{routes}}}]}}"#
        );
        loaded(&config).unwrap_err()
    };
    for prefix in ["wiki", "/", "/a/../b", "/a?b", "/a#b", "/a b", "/https://x"] {
        let said = refused(&format!(r#"{{"{prefix}":"https://b.test"}}"#));
        assert!(said.contains("start it with /"), "{prefix}: {said}");
    }
    let plain = refused(r#"{"/wiki":"http://b.test"}"#);
    assert!(plain.contains("must start with https://"), "{plain}");
    let listed = refused(r#"["/wiki"]"#);
    assert!(listed.contains("not an object"), "{listed}");
}

#[test]
fn plain_http_is_taken_only_when_the_parsed_host_is_the_loopback() {
    for url in [
        "http://localhost.evil.example",
        "http://localhost@evil.example",
        "http://127.0.0.1.evil.example/x",
        "http://127.0.0.1@evil.example",
    ] {
        let config = format!(r#"{{"connectors":[{{"name":"a","url":"{url}"}}]}}"#);
        let said = loaded(&config).unwrap_err();
        assert!(said.contains("must start with https://"), "{url}: {said}");
        let routed = format!(
            r#"{{"connectors":[{{"name":"a","url":"https://a.test","routes":{{"/w":"{url}"}}}}]}}"#
        );
        assert!(loaded(&routed).is_err(), "{url}");
    }
    for url in [
        "http://localhost:8080/x",
        "http://127.0.0.1",
        "http://[::1]:9/",
    ] {
        let config = format!(r#"{{"connectors":[{{"name":"a","url":"{url}"}}]}}"#);
        assert!(loaded(&config).is_ok(), "{url}");
    }
}
