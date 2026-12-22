use super::super::catalog::testing::find;
use super::super::catalog::{self, Preset};
use super::{browser_label, cloud, elsewhere, moved, plan, restart, signs_in_at, token_label, url};
use sdk::ports::Reply;
use std::cell::RefCell;

fn reply(status: u16, body: &str) -> Reply {
    Reply {
        status,
        body: body.to_string(),
    }
}

#[test]
fn only_a_plain_cloud_id_from_a_found_site_leads_to_the_gateway() {
    let found = reply(200, r#"{"cloudId":"a1b2-c3d4"}"#);
    assert_eq!(cloud(&found).as_deref(), Some("a1b2-c3d4"));
    assert_eq!(cloud(&reply(404, r#"{"cloudId":"a1"}"#)), None);
    assert_eq!(cloud(&reply(200, r#"{"cloudId":"../admin"}"#)), None);
    assert_eq!(cloud(&reply(200, r#"{"cloudId":""}"#)), None);
    assert_eq!(cloud(&reply(200, "<html>")), None);
}

#[test]
fn a_restart_is_asked_only_when_the_browser_tools_did_not_load_at_start() {
    assert_eq!(restart("Figma", true), None);
    let note = restart("Figma", false).unwrap_or_default();
    assert!(
        note.contains("start it again") && note.contains("Figma"),
        "{note}"
    );
}

#[test]
fn a_refused_place_hands_the_credentials_to_the_other_fixed_places_in_order() {
    let datadog = find("datadog").unwrap();
    let asked = RefCell::new(Vec::new());
    let found = elsewhere(&datadog, "https://api.datadoghq.com", |url| {
        asked.borrow_mut().push(url.to_string());
        url == "https://api.us5.datadoghq.com"
    });
    assert_eq!(
        found.map(|(_, url)| url),
        Some("https://api.us5.datadoghq.com")
    );
    assert_eq!(
        asked.into_inner(),
        [
            "https://api.us3.datadoghq.com",
            "https://api.us5.datadoghq.com"
        ]
    );
    assert_eq!(
        elsewhere(&datadog, "https://api.datadoghq.com", |_| false),
        None
    );
    let sonar = find("sonarqube").unwrap();
    let tried = RefCell::new(Vec::new());
    elsewhere(&sonar, "https://sonarcloud.io", |url| {
        tried.borrow_mut().push(url.to_string());
        false
    });
    assert_eq!(tried.into_inner(), ["https://sonarqube.us"]);
}

#[test]
fn connecting_at_another_place_names_both_places() {
    let datadog = find("datadog").unwrap();
    let said = moved(
        &datadog,
        "Datadog US5, us5.datadoghq.com",
        "https://api.datadoghq.com",
    );
    assert_eq!(
        said,
        "Connected Datadog at Datadog US5, us5.datadoghq.com: the credentials belong there, not to Datadog US1, app.datadoghq.com."
    );
}

fn shown(preset: &str) -> Vec<(String, Vec<String>, bool)> {
    let plan = plan(&find(preset).unwrap(), "");
    let each = plan.steps.into_iter();
    each.map(|step| (step.header, step.choices, step.needs.is_some()))
        .collect()
}

#[test]
fn datadog_offers_the_sign_in_first_asks_the_site_for_both_ways_and_keys_only_for_the_service_account()
 {
    let datadog = find("datadog").unwrap();
    let steps = shown("datadog");
    let headers: Vec<&str> = steps.iter().map(|(header, _, _)| header.as_str()).collect();
    assert_eq!(headers, ["How", "Where", "API key", "App key"]);
    assert_eq!(
        steps[0].1,
        [datadog.signin_label.clone(), datadog.token_label.clone()]
    );
    assert!(!steps[1].2 && steps[2].2 && steps[3].2);
    let us5 = signs_in_at(&datadog, "https://api.us5.datadoghq.com");
    assert_eq!(us5, Ok("https://mcp.us5.datadoghq.com/v1/mcp"));
    assert!(signs_in_at(&datadog, "https://elsewhere.test").is_err());
    assert!(signs_in_at(&find("jira").unwrap(), "https://jira.test").is_err());
}

#[test]
fn figma_keeps_the_browser_and_the_token_and_jira_asks_no_way() {
    let figma = find("figma").unwrap();
    assert_eq!(
        shown("figma")[0].1,
        [
            figma.signin_label.clone(),
            browser_label().to_string(),
            figma.token_label.clone()
        ]
    );
    assert!(!token_label().is_empty());
    assert!(shown("jira").iter().all(|(header, _, _)| header != "How"));
}

fn hosted(places: &str) -> Preset {
    let entry = r#"{"name":"cloud","label":"Cloud","url":"https://mcp.one.test/mcp",PLACES
        "signin":{"kind":"mcp","servers":[{"api":"https://mcp.one.test/mcp","mcp":"https://mcp.one.test/mcp"},
            {"api":"https://mcp.two.test/mcp","mcp":"https://mcp.two.test/mcp"}]}}"#;
    catalog::preset(&json::parse(&entry.replace("PLACES", places)).unwrap()).unwrap()
}

#[test]
fn a_service_that_only_signs_in_asks_at_most_where_and_goes_to_that_server() {
    assert!(plan(&hosted(""), "").steps.is_empty());
    let places = r#""places":[{"label":"One","url":"https://mcp.one.test/mcp"},{"label":"Two","url":"https://mcp.two.test/mcp"}],"#;
    let cloud = hosted(places);
    let headers: Vec<String> = plan(&cloud, "")
        .steps
        .into_iter()
        .map(|step| step.header)
        .collect();
    assert_eq!(headers, ["Where"]);
    let two = url(&cloud, "", "Two", "");
    assert_eq!(signs_in_at(&cloud, &two), Ok("https://mcp.two.test/mcp"));
}
