use super::{Tracker, instant, plain};
use crate::settings::Jira;
use crate::testing::parsed;
use std::sync::Arc;
use testkit::ScriptedHttp;

fn jira() -> Jira {
    Jira {
        url: "https://api.atlassian.com/ex/jira/1".to_string(),
        user: "me".to_string(),
        token: "t".to_string(),
        wiki: None,
        site: String::new(),
    }
}

#[test]
fn a_document_in_atlassian_s_format_reads_as_plain_text_with_lists() {
    let document = parsed(
        r#"{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Ship it."}]},{"type":"bulletList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"one"}]}]}]}]}"#,
    );
    assert_eq!(plain(Some(&document)), "Ship it.\n\n- one");
    assert_eq!(plain(Some(&parsed(r#""words""#))), "words");
    assert_eq!(plain(None), "");
}

#[test]
fn a_stamp_is_read_in_its_own_zone() {
    let utc = instant("2026-12-19T12:00:00.000+0000").unwrap();
    assert_eq!(instant("2026-12-19T09:00:00.000-0300"), Some(utc));
    assert_eq!(instant("2026-12-19T12:00:00Z"), Some(utc));
    assert_eq!(instant("soon"), None);
}

#[test]
fn a_search_falls_back_to_the_older_address_and_links_to_the_site() {
    let http = Arc::new(ScriptedHttp::default());
    http.says(200, r#"{"baseUrl":"https://acme.atlassian.net/"}"#, &[]);
    http.says(410, "gone", &[]);
    http.says(
        200,
        r#"{"issues":[{"key":"A-1","self":"https://api.atlassian.com/x","fields":{"summary":"Ship","status":{"name":"To Do"}}}]}"#,
        &[],
    );
    let found = Tracker::new(http.clone())
        .search(&jira(), "project = A")
        .unwrap();
    assert_eq!(found[0].link, "https://acme.atlassian.net/browse/A-1");
    assert_eq!(
        (found[0].title.as_str(), found[0].status.as_str()),
        ("Ship", "To Do")
    );
    let calls = http.calls.lock().unwrap();
    assert!(
        calls[1]
            .0
            .contains("/rest/api/3/search/jql?jql=project%20%3D%20A&")
    );
    assert!(calls[2].0.contains("/rest/api/2/search?"));
}

#[test]
fn a_transition_is_found_by_the_status_it_leads_to_and_a_refusal_says_where() {
    let http = Arc::new(ScriptedHttp::default());
    let listed = r#"{"transitions":[{"id":"4","name":"Go","to":{"name":"In Progress"}}]}"#;
    http.says(200, listed, &[]);
    http.says(204, "", &[]);
    http.says(200, listed, &[]);
    http.says(403, "no", &[]);
    let tracker = Tracker::new(http.clone());
    let moved = tracker.transition(&jira(), "A-1", &["in progress"]);
    assert_eq!(moved, Ok(Some("In Progress".to_string())));
    assert_eq!(
        http.calls.lock().unwrap()[1].2,
        r#"{"transition":{"id":"4"}}"#
    );
    assert_eq!(tracker.transition(&jira(), "A-1", &["Done"]), Ok(None));
    let refused = tracker.comment(&jira(), "A-1", "x").unwrap_err();
    assert!(refused.starts_with("Jira answered 403 on /rest/api/2/issue/A-1/comment"));
}

#[test]
fn an_issue_brings_its_assignee_and_priority_from_the_cloud_or_a_server() {
    let http = Arc::new(ScriptedHttp::default());
    http.says(200, r#"{"baseUrl":"https://acme.atlassian.net"}"#, &[]);
    http.says(
        200,
        r#"{"issues":[{"key":"A-1","fields":{"assignee":{"accountId":"acc-1","displayName":"Ana","emailAddress":"ana@acme.test"},"priority":{"name":"High"}}},{"key":"A-2","fields":{"assignee":{"key":"JIRAUSER1","name":"bia","displayName":"Bia"}}},{"key":"A-3","fields":{"assignee":null}}]}"#,
        &[],
    );
    http.says(200, r#"{"accountId":"acc-1"}"#, &[]);
    let tracker = Tracker::new(http.clone());
    let found = tracker.search(&jira(), "x").unwrap();
    let first = &found[0].assignee;
    assert_eq!(
        (
            first.account.as_str(),
            first.name.as_str(),
            first.email.as_str()
        ),
        ("acc-1", "Ana", "ana@acme.test")
    );
    assert_eq!(found[0].priority, "High");
    assert_eq!(found[1].assignee.account, "JIRAUSER1");
    assert_eq!(
        (found[2].assignee.name.as_str(), found[2].priority.as_str()),
        ("", "")
    );
    assert_eq!(tracker.account(&jira()), Ok("acc-1".to_string()));
    assert!(
        http.calls.lock().unwrap()[1]
            .0
            .contains("assignee,priority")
    );
}
