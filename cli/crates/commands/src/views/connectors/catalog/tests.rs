use super::testing::catalog;
use super::{Catalog, Signin, preset, watching};

fn refused(entry: &str) -> String {
    preset(&json::parse(entry).unwrap()).unwrap_err()
}

const PLAIN: &str = r#"{"name":"tracker","label":"Tracker","url":"https://t.test","token":"T_TOKEN",
    "asks":[{"key":"T_TOKEN","header":"Token","title":"Its token","secret":true}],
    "probes":[{"path":"/me"}],"about":"GET /me"}"#;

#[test]
fn the_secrets_are_every_variable_a_preset_reads() {
    let all = catalog().secrets();
    assert!(
        ["JIRA_TOKEN", "JIRA_USER", "DD_APP_KEY", "FIGMA_SESSION"]
            .iter()
            .all(|name| all.iter().any(|each| each == name))
    );
    assert!(!all.iter().any(String::is_empty));
}

#[test]
fn a_preset_a_plugin_declares_is_read_with_every_way_to_sign_in() {
    let catalog = catalog();
    assert_eq!(catalog.presets.len(), 6);
    let kinds: Vec<&str> = catalog
        .presets
        .iter()
        .map(|each| match each.signin {
            Signin::None => "none",
            Signin::Mcp(_) => "mcp",
            Signin::Handed(_) => "handed",
            Signin::Session(_) => "session",
            Signin::Gh => "gh",
        })
        .collect();
    assert!(
        ["none", "mcp", "handed", "session"]
            .iter()
            .all(|kind| kinds.contains(kind))
    );
    let plain = preset(&json::parse(PLAIN).unwrap()).unwrap();
    assert_eq!(
        (plain.name.as_str(), plain.probes[0].1.as_str()),
        ("tracker", "")
    );
    assert_eq!(
        catalog.watching("datadog").map(|each| each.name),
        Some("datadog-sre".into())
    );
}

#[test]
fn a_preset_that_could_leak_a_secret_or_call_elsewhere_is_refused_with_why() {
    let plain = |from: &str, to: &str| refused(&PLAIN.replace(from, to));
    assert!(plain("https://t.test", "http://t.test").contains("https://"));
    assert!(plain("\"secret\":true", "\"secret\":false").contains("hidden"));
    assert!(plain("\"tracker\"", "\"Tracker Pro\"").contains("lower-case"));
    assert!(plain("/me\"}", "me\"}").contains("probes"));
    let header = PLAIN.replace(
        "\"probes\"",
        "\"headers\":{\"X-Key\":\"$OTHER\"},\"probes\"",
    );
    assert!(refused(&header).contains("headers send"));
    let signin = PLAIN.replace("\"probes\"", "\"signin\":{\"kind\":\"magic\"},\"probes\"");
    assert!(refused(&signin).contains("use mcp, handed, session or gh"));
    assert!(refused(r#"{"name":"x","label":7}"#).contains("must be text"));
}

#[test]
fn a_name_already_offered_is_left_out() {
    let mut catalog = Catalog::default();
    let entry = json::parse(PLAIN).unwrap();
    catalog.add(preset(&entry).unwrap()).unwrap();
    let twice = catalog.add(preset(&entry).unwrap()).unwrap_err();
    assert!(
        twice.contains("already offers a service named tracker"),
        "{twice}"
    );
    let watch = json::parse(
        r#"{"service":"tracker","name":"tracker-new","label":"New tasks","path":"/new","items":"issues","key":"id","title":"summary","prompt":"Triage the new task."}"#,
    )
    .unwrap();
    catalog.watch(watching(&watch).unwrap()).unwrap();
    assert!(catalog.watch(watching(&watch).unwrap()).is_err());
    let unrooted = json::parse(r#"{"service":"tracker","name":"n","path":"new"}"#).unwrap();
    assert!(watching(&unrooted).unwrap_err().contains("starts with /"));
}

#[test]
fn routes_come_only_with_a_gateway_each_a_path_sent_to_an_https_address() {
    let with = |extra: &str| PLAIN.replace(r#""about""#, &format!(r#"{extra},"about""#));
    let bare = refused(&with(
        r#""routes":{"/wiki":"https://api.test/ex/confluence"}"#,
    ));
    assert!(bare.contains("only with a gateway"), "{bare}");
    let gateway = r#""gateway":"https://api.test/ex/jira","routes":"#;
    for routes in [
        r#"{"wiki":"https://api.test/ex/confluence"}"#,
        r#"{"/a/../b":"https://api.test/ex/confluence"}"#,
        r#"{"/wiki":"http://api.test/ex/confluence"}"#,
    ] {
        let said = refused(&with(&format!("{gateway}{routes}")));
        assert!(said.contains("each of its routes"), "{routes}: {said}");
    }
    let fine = with(&format!(
        r#"{gateway}{{"/wiki":"https://api.test/ex/confluence"}}"#
    ));
    let read = preset(&json::parse(&fine).unwrap()).unwrap();
    assert_eq!(
        read.routes,
        vec![(
            "/wiki".to_string(),
            "https://api.test/ex/confluence".to_string()
        )]
    );
}

#[test]
fn a_preset_may_bring_its_mark_as_one_svg_path_and_nothing_else() {
    let with = |mark: &str| PLAIN.replace(r#""about""#, &format!(r#""mark":"{mark}","about""#));
    let drawn = preset(&json::parse(&with("M0 0h24v24H0z")).unwrap()).unwrap();
    assert_eq!(drawn.mark, "M0 0h24v24H0z");
    assert_eq!(preset(&json::parse(PLAIN).unwrap()).unwrap().mark, "");
    for wrong in ["M0 0\\\"/><script>", "url(#a)", &"M0 0".repeat(1001)] {
        assert!(refused(&with(wrong)).contains("mark"), "{wrong}");
    }
}

const HOSTED: &str = r#"{"name":"board","label":"Board","url":"https://mcp.t.test/mcp",
    "signin":{"kind":"mcp","servers":[{"api":"https://mcp.t.test/mcp","mcp":"https://mcp.t.test/mcp"}]}}"#;

#[test]
fn a_service_that_only_signs_in_needs_nothing_but_its_mcp_server() {
    let read = preset(&json::parse(HOSTED).unwrap()).unwrap();
    assert!(read.hosted());
    let elsewhere = HOSTED.replace(
        r#""url":"https://mcp.t.test/mcp""#,
        r#""url":"https://t.test""#,
    );
    assert!(refused(&elsewhere).contains("MCP server for its url"));
    let probed = HOSTED.replace(r#""signin""#, r#""probes":[{"path":"/me"}],"signin""#);
    assert!(refused(&probed).contains("only signs in"));
    let bare = PLAIN.replace(r#""token":"T_TOKEN","#, "");
    assert!(refused(&bare).contains("hidden field"));
}
