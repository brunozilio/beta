use super::offer;
use commands::views::connectors::catalog::{preset, watching};
use json::Value;

const SERVICES: [&str; 16] = [
    "atlassian",
    "zephyr",
    "sonarqube",
    "veracode",
    "figma",
    "datadog",
    "github",
    "gitlab",
    "aws",
    "linear",
    "sentry",
    "grafana",
    "notion",
    "cloudflare",
    "vercel",
    "supabase",
];

#[test]
fn every_service_is_one_the_program_takes() {
    let offer = offer().unwrap();
    let names: Vec<String> = offer
        .connectors
        .iter()
        .map(|each| preset(each).unwrap().name)
        .collect();
    assert_eq!(names, SERVICES);
}

#[test]
fn every_service_brings_its_own_mark() {
    let offer = offer().unwrap();
    for each in &offer.connectors {
        let read = preset(each).unwrap();
        assert!(!read.mark.is_empty(), "{}", read.name);
    }
}

#[test]
fn github_never_takes_the_variable_gh_itself_reads_from_the_commands() {
    let offer = offer().unwrap();
    let github = offer.connectors.iter().map(|each| preset(each).unwrap());
    let github = github.into_iter().find(|each| each.name == "github");
    assert_eq!(github.unwrap().token, "GITHUB_CONNECTOR_TOKEN");
}

#[test]
fn the_alert_watch_is_one_the_program_takes_and_carries_its_prompt() {
    let offer = offer().unwrap();
    assert_eq!(offer.watches.len(), 1);
    let read = watching(&offer.watches[0]).unwrap();
    assert_eq!(
        (read.service.as_str(), read.name.as_str()),
        ("datadog", "datadog-sre")
    );
    let prompt = offer.watches[0].get("prompt").and_then(Value::as_str);
    let prompt = prompt.unwrap_or_default();
    assert!(prompt.contains("Load the incident skill") && prompt.contains("the sre agent"));
}

#[test]
fn one_atlassian_account_reaches_jira_through_its_gateway_and_confluence_under_wiki() {
    let offer = offer().unwrap();
    let atlassian = offer
        .connectors
        .iter()
        .find(|each| each.get("name").and_then(Value::as_str) == Some("atlassian"))
        .unwrap();
    let text = |key: &str| {
        atlassian
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    assert_eq!(text("gateway"), "https://api.atlassian.com/ex/jira");
    let wiki = atlassian
        .get("routes")
        .and_then(|routes| routes.get("/wiki"));
    assert_eq!(
        wiki.and_then(Value::as_str),
        Some("https://api.atlassian.com/ex/confluence")
    );
    assert!(
        text("about").contains("/rest/api/2/issue/")
            && text("about").contains("/wiki/api/v2/pages")
    );
}

#[test]
fn veracode_is_signed_with_its_own_scheme() {
    let offer = offer().unwrap();
    let veracode = offer
        .connectors
        .iter()
        .find(|each| each.get("name").and_then(Value::as_str) == Some("veracode"));
    let scheme = veracode
        .and_then(|each| each.get("scheme"))
        .and_then(Value::as_str);
    assert_eq!(scheme, Some("veracode"));
    let schemes: Vec<&str> = offer.signers.iter().map(|each| each.scheme()).collect();
    assert_eq!(schemes, ["veracode"]);
}

#[test]
fn every_text_a_service_shows_is_translated_here_or_by_the_program() {
    let offer = offer().unwrap();
    for (language, files) in words::catalogs() {
        let program: Vec<&str> = files
            .iter()
            .flat_map(|(_, text)| text.lines())
            .filter_map(|line| line.split('\t').next())
            .collect();
        let gaps = commands::fixtures::untranslated(
            &offer.connectors,
            &offer.watches,
            &offer.words,
            &program,
        );
        assert!(gaps.is_empty(), "{language}: {gaps:?}");
    }
}

#[test]
fn the_skills_and_agents_are_offered_with_the_brand_filled_in() {
    let offer = offer().unwrap();
    assert_eq!(offer.skills.len(), super::SKILLS.len());
    assert_eq!(offer.agents.len(), super::AGENTS.len());
    for each in offer.skills.iter().chain(&offer.agents) {
        assert!(!each.document.contains("{folder}"), "{}", each.name);
        assert!(!each.document.contains("{name}"), "{}", each.name);
    }
}

#[test]
fn every_skill_the_menus_show_is_described_in_every_language() {
    let offer = offer().unwrap();
    for (language, text) in &offer.words {
        for skill in &offer.skills {
            let described = skill
                .document
                .lines()
                .find_map(|line| line.strip_prefix("description: "))
                .unwrap_or_default()
                .trim_matches('"')
                .to_string();
            let line = format!("\n{described}\t");
            assert!(
                format!("\n{text}").contains(&line),
                "{language}: {}",
                skill.name
            );
        }
    }
}
