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
    assert!(refused(&signin).contains("use mcp, handed or session"));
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
        r#"{"service":"tracker","name":"tracker-new","label":"New tasks","path":"/new","items":"issues","key":"id","title":"summary"}"#,
    )
    .unwrap();
    catalog.watch(watching(&watch).unwrap()).unwrap();
    assert!(catalog.watch(watching(&watch).unwrap()).is_err());
    let unrooted = json::parse(r#"{"service":"tracker","name":"n","path":"new"}"#).unwrap();
    assert!(watching(&unrooted).unwrap_err().contains("starts with /"));
}

fn texts(entry: &json::Value, key: &str, fields: &[&str]) -> Vec<String> {
    let list = entry.get(key).and_then(json::Value::as_array);
    let each = list
        .unwrap_or_default()
        .iter()
        .flat_map(|item| fields.iter().filter_map(|field| item.get(field)?.as_str()));
    each.filter(|text| !text.is_empty())
        .map(str::to_string)
        .collect()
}

#[test]
fn every_text_a_known_service_shows_is_translated_in_every_language() {
    let mut shown = Vec::new();
    for each in builtin::tools::connector::known("connectors") {
        shown.extend(texts(&each, "asks", &["header", "title"]));
        shown.extend(texts(&each, "probes", &["refused"]));
        let labels = ["signin_label", "token_label"].map(|key| each.get(key)?.as_str());
        let labels = labels.into_iter().flatten().filter(|text| !text.is_empty());
        shown.extend(labels.map(str::to_string));
    }
    let watches = builtin::tools::connector::known("watches");
    shown.extend(
        watches
            .iter()
            .filter_map(|each| Some(each.get("label")?.as_str()?.to_string())),
    );
    assert!(shown.len() > 20);
    for (language, files) in sys::words::catalogs() {
        let known: Vec<&str> = files
            .iter()
            .flat_map(|(_, text)| text.lines())
            .filter_map(|line| line.split('\t').next())
            .collect();
        let missing: Vec<&String> = shown
            .iter()
            .filter(|text| !known.contains(&text.as_str()))
            .collect();
        assert!(missing.is_empty(), "{language}: {missing:?}");
    }
    assert_eq!(Catalog::known().presets.len(), 6);
    assert!(Catalog::known().watching("datadog").is_some());
}
