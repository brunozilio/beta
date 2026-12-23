use crate::tools::connector::grant::{self, Grant};
use crate::tools::connector::testing::{CONFIG, READY, get, loaded, variable};
use crate::tools::connector::{config::load, tools};
use testkit::{Rig, args};

#[test]
fn with_no_connector_the_tools_say_how_to_connect_one_and_see_one_added_later() {
    let rig = Rig::new();
    let none = load(&json::Value::Null, &variable(), &rig.vault).unwrap();
    assert!(none.is_empty() && loaded(r#"{"model":"m"}"#).unwrap().is_empty());
    let shared = super::super::Shared::new(none);
    let tools = tools(&shared);
    assert!(
        tools[0]
            .run(&rig.ctx(), &args("{}"))
            .unwrap()
            .contains("/tools")
    );
    shared.held().extend(loaded(CONFIG).unwrap());
    assert!(
        tools[0]
            .run(&rig.ctx(), &args("{}"))
            .unwrap()
            .contains("- jira (REST)")
    );
}

#[test]
fn no_arguments_lists_the_services_and_an_unknown_one_says_which_exist() {
    let rig = Rig::new();
    let listed = get(&rig, "{}").unwrap();
    assert!(listed.contains("- jira (REST): The tracker."));
    assert!(listed.contains("- atlas (MCP): Jira by MCP."));
    let unknown = get(&rig, r#"{"service":"nope","path":"/x"}"#).unwrap_err();
    assert!(unknown.contains("no service named nope") && unknown.contains("- figma"));
}

#[test]
fn a_signed_in_service_sends_its_token_renews_it_when_it_ends_and_keeps_the_new_one() {
    let config = r#"{"connectors":[{"name":"docs","kind":"mcp","url":"https://mcp.test/mcp","auth":"grant"}]}"#;
    let config = json::parse(config).unwrap();
    let rig = Rig::new();
    let missing = load(&config, &variable(), &rig.vault).unwrap();
    let tools_without = tools(&super::super::Shared::new(missing));
    let list = args(r#"{"service":"docs"}"#);
    let error = tools_without[0].run(&rig.ctx(), &list).unwrap_err();
    assert!(error.contains("/tools") && rig.http.calls.lock().unwrap().is_empty());
    let held = Grant {
        access: "old".to_string(),
        refresh: "again".to_string(),
        expires_ms: 1,
        token_url: "https://as.test/token".to_string(),
        client_id: "c1".to_string(),
        client_secret: String::new(),
        scope: String::new(),
    };
    grant::keep(&rig.vault, "docs", Some(&held)).unwrap();
    let rig = rig
        .http_says(200, r#"{"access_token":"new","expires_in":3600}"#)
        .http_says(200, READY)
        .http_says(200, r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#);
    let services = load(&config, &variable(), &rig.vault).unwrap();
    tools(&super::super::Shared::new(services))[0]
        .run(&rig.ctx(), &list)
        .unwrap();
    let calls = rig.http.calls.lock().unwrap();
    assert_eq!(calls[0].0, "https://as.test/token");
    assert!(
        calls[1]
            .1
            .contains(&("Authorization".into(), "Bearer new".into()))
    );
    let kept = grant::of(&rig.vault, "docs").unwrap().unwrap();
    assert_eq!(kept.access, "new");
}

const MACHINE: &str = r#"{"connectors":[{"name":"ops","kind":"mcp","url":"https://mcp.test/mcp","auth":"client_credentials",
        "client_id":"OPS_ID","client_secret":"OPS_SECRET","scope":"read","token_url":"https://as.test/token"}]}"#;

fn machine_env() -> testkit::Memory {
    let env = variable();
    env.set_var("OPS_ID", "svc");
    env.set_var("OPS_SECRET", "s3");
    env
}

#[test]
fn a_program_account_gets_its_token_before_the_first_call_and_reuses_it_while_it_lasts() {
    let config = json::parse(MACHINE).unwrap();
    let listed = r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#;
    let rig = Rig::new()
        .http_says(200, r#"{"access_token":"m2m","expires_in":3600}"#)
        .http_says(200, READY)
        .http_says(200, listed)
        .http_says(200, READY)
        .http_says(200, listed);
    let services = load(&config, &machine_env(), &rig.vault).unwrap();
    let tools = tools(&super::super::Shared::new(services));
    let list = args(r#"{"service":"ops"}"#);
    tools[0].run(&rig.ctx(), &list).unwrap();
    tools[0].run(&rig.ctx(), &list).unwrap();
    let calls = rig.http.calls.lock().unwrap();
    assert_eq!(calls.len(), 5);
    assert_eq!(calls[0].0, "https://as.test/token");
    assert!(calls[0].2.contains("grant_type=client_credentials"));
    assert!(
        calls[3]
            .1
            .contains(&("Authorization".into(), "Bearer m2m".into()))
    );
    assert_eq!(grant::of(&rig.vault, "ops").unwrap().unwrap().access, "m2m");
}

#[test]
fn a_call_refused_for_missing_scopes_drops_the_token_and_the_next_one_asks_for_them() {
    let config = json::parse(MACHINE).unwrap();
    let rig = Rig::new()
        .http_says(200, r#"{"access_token":"m2m","expires_in":3600}"#)
        .http_says(200, READY);
    rig.http.says(
        403,
        "",
        &[(
            "WWW-Authenticate",
            r#"Bearer error="insufficient_scope", scope="write""#,
        )],
    );
    let services = load(&config, &machine_env(), &rig.vault).unwrap();
    let tools = tools(&super::super::Shared::new(services));
    let call = args(r#"{"service":"ops","tool":"deploy"}"#);
    let error = tools[2].run(&rig.ctx(), &call).unwrap_err();
    assert!(error.contains("needs more access (write)") && error.contains("make the call again"));
    let kept = grant::of(&rig.vault, "ops").unwrap().unwrap();
    assert_eq!((kept.access.as_str(), kept.scope.as_str()), ("", "write"));
    let rig = rig
        .http_says(200, r#"{"access_token":"wider","expires_in":3600}"#)
        .http_says(200, READY)
        .http_says(200, r#"{"jsonrpc":"2.0","id":2,"result":{"content":[]}}"#);
    tools[2].run(&rig.ctx(), &call).unwrap();
    let calls = rig.http.calls.lock().unwrap();
    assert!(calls[3].2.contains("scope=read+write"));
}

#[test]
fn a_program_account_without_its_secret_is_named_at_the_call() {
    let config = json::parse(MACHINE).unwrap();
    let rig = Rig::new();
    let services = load(&config, &variable(), &rig.vault).unwrap();
    let error = tools(&super::super::Shared::new(services))[0]
        .run(&rig.ctx(), &args(r#"{"service":"ops"}"#))
        .unwrap_err();
    assert!(error.contains("OPS_ID"));
    assert!(rig.http.calls.lock().unwrap().is_empty());
    let none = r#"{"connectors":[{"name":"ops","kind":"mcp","url":"https://mcp.test/mcp","auth":"client_credentials","client_id":"OPS_ID"}]}"#;
    let services = load(&json::parse(none).unwrap(), &machine_env(), &rig.vault).unwrap();
    assert!(
        services[0]
            .headers
            .clone()
            .unwrap_err()
            .contains("client_secret")
    );
    let entry = json::parse(MACHINE).unwrap();
    let entry = &entry.get("connectors").unwrap().as_array().unwrap()[0];
    assert_eq!(
        crate::tools::connector::variables(entry),
        ["OPS_ID", "OPS_SECRET"]
    );
}

#[test]
fn a_sign_in_another_session_renewed_is_taken_from_where_it_is_kept() {
    let config = r#"{"connectors":[{"name":"docs","kind":"mcp","url":"https://mcp.test/mcp","auth":"grant"}]}"#;
    let config = json::parse(config).unwrap();
    let rig = Rig::new();
    let grant = |access: &str, expires_ms: i64| Grant {
        access: access.to_string(),
        refresh: format!("{access}-refresh"),
        expires_ms,
        token_url: "https://as.test/token".to_string(),
        client_id: "c1".to_string(),
        ..Grant::default()
    };
    grant::keep(&rig.vault, "docs", Some(&grant("old", 1))).unwrap();
    let services = load(&config, &variable(), &rig.vault).unwrap();
    let now = 1_000_000;
    let taken = || super::renewed((&rig.http, &rig.vault), &services[0], now);
    grant::keep(&rig.vault, "docs", Some(&grant("theirs", 9_000_000))).unwrap();
    assert!(
        taken()
            .unwrap()
            .is_some_and(|taken| taken.access == "theirs")
    );
    assert!(rig.http.calls.lock().unwrap().is_empty());
}
