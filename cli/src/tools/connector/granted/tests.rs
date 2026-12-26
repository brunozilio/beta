use super::Grants;
use json::Value;

const GIVEN: &str = r#"[
    {"name":"jira","url":"","servers":["https://mcp.jira.test/v1/"],"changes":false},
    {"name":"docs","url":"https://docs.test/mcp","servers":[],"changes":true}]"#;

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

fn entry(name: &str, kind: &str, url: &str) -> Value {
    parsed(&format!(
        r#"{{"name":"{name}","kind":"{kind}","url":"{url}"}}"#
    ))
}

#[test]
fn only_what_was_approved_connects_and_only_at_the_address_that_was_approved() {
    let grants = Grants::needed(Some(&parsed(GIVEN)));
    for (name, kind, url, fits) in [
        ("jira", "rest", "https://corp.jira.test", true),
        ("jira", "mcp", "https://mcp.jira.test/v1", true),
        ("jira", "mcp", "https://other.test/mcp", false),
        ("jira", "browser", "https://corp.jira.test", false),
        ("docs", "mcp", "https://docs.test/mcp/", true),
        ("docs", "mcp", "https://other.test/mcp", false),
        ("docs", "rest", "https://docs.test/mcp", false),
        ("mail", "rest", "https://mail.test", false),
    ] {
        let told = grants.fits(&entry(name, kind, url), None);
        assert_eq!(told.is_ok(), fits, "{name} {kind} {url}");
    }
    assert!(grants.named("mail").unwrap_err().contains("administrator"));
    assert!(grants.only_reads("jira") && !grants.only_reads("docs"));
}

#[test]
fn what_was_connected_before_stays_while_its_address_does() {
    let grants = Grants::needed(None);
    let held = entry("mail", "", "https://mail.test/");
    let again = entry("mail", "rest", "https://mail.test");
    assert!(grants.fits(&again, Some(&held)).is_ok());
    let moved = entry("mail", "rest", "https://other.test");
    assert!(grants.fits(&moved, Some(&held)).is_err());
    assert!(!grants.only_reads("mail"));
}

#[test]
fn whoever_needs_no_approval_connects_anything() {
    let grants = Grants::default();
    let any = entry("mail", "mcp", "https://mail.test");
    assert!(grants.fits(&any, None).is_ok() && grants.named("mail").is_ok());
    assert!(!grants.only_reads("mail"));
}
