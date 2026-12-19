use super::super::catalog::testing::find;
use super::routes;
use json::Value;

#[test]
fn a_connection_through_the_gateway_sends_each_route_to_the_same_cloud() {
    let jira = find("jira").unwrap();
    let found = routes(Some(&jira), "https://api.atlassian.com/ex/jira/a1b2-c3d4");
    let (key, value) = found.unwrap();
    assert_eq!(key, "routes");
    assert_eq!(
        value.get("/wiki").and_then(Value::as_str),
        Some("https://api.atlassian.com/ex/confluence/a1b2-c3d4")
    );
}

#[test]
fn a_connection_to_the_site_or_without_a_preset_carries_no_routes() {
    let jira = find("jira").unwrap();
    assert!(routes(Some(&jira), "https://corp.atlassian.net").is_none());
    assert!(routes(Some(&jira), "https://api.atlassian.com/ex/jira").is_none());
    assert!(routes(Some(&jira), "https://api.atlassian.com/ex/jira/a1/b2").is_none());
    assert!(routes(None, "https://api.atlassian.com/ex/jira/a1").is_none());
    let zephyr = find("zephyr").unwrap();
    assert!(routes(Some(&zephyr), "https://api.zephyrscale.smartbear.com/v2/a1").is_none());
}
