use crate::tools::connector::granted::Grants;
use crate::tools::connector::testing::{CONFIG, get, loaded, mcp_rig, offered_tools};
use crate::tools::connector::{Shared, tools};
use testkit::{Rig, args};

#[test]
fn an_mcp_service_lists_its_tools_and_runs_one_with_the_credentials() {
    let rig = mcp_rig(
        r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"get_issue","description":"Read an issue."}]}}"#,
    );
    let listed = get(&rig, r#"{"service":"atlas"}"#).unwrap();
    assert!(listed.contains("- get_issue: Read an issue.") && listed.contains("ConnectorCall"));
    let rig = mcp_rig(
        r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"ABC-1: fix"}]}}"#,
    );
    let input = args(r#"{"service":"atlas","tool":"get_issue","arguments":"{\"key\":\"ABC-1\"}"}"#);
    assert_eq!(
        offered_tools()[2].run(&rig.ctx(), &input).unwrap(),
        "ABC-1: fix"
    );
    let calls = rig.http.calls.lock().unwrap();
    assert_eq!(calls[1].0, "https://mcp.test/mcp");
    assert!(
        calls[1]
            .1
            .contains(&("Authorization".into(), "Bearer s3cret".into()))
    );
    assert!(calls[1].2.contains(r#""name":"get_issue""#));
}

#[test]
fn each_kind_refuses_the_call_of_the_other_and_says_which_to_use() {
    let rig = Rig::new();
    let tools = offered_tools();
    let post = args(r#"{"service":"atlas","path":"/x","body":"{}"}"#);
    assert!(
        tools[1]
            .run(&rig.ctx(), &post)
            .unwrap_err()
            .contains("ConnectorCall")
    );
    let call = args(r#"{"service":"jira","tool":"get_issue"}"#);
    assert!(
        tools[2]
            .run(&rig.ctx(), &call)
            .unwrap_err()
            .contains("ConnectorPost")
    );
    let list = args(r#"{"service":"atlas","tool":"x","arguments":"[1]"}"#);
    assert!(
        tools[2]
            .run(&rig.ctx(), &list)
            .unwrap_err()
            .contains("JSON object")
    );
    assert!(
        loaded(r#"{"connectors":[{"name":"a","kind":"soap","url":"https://a.test"}]}"#).is_err()
    );
    assert!(rig.http.calls.lock().unwrap().is_empty());
}

#[test]
fn a_service_approved_only_to_read_changes_nothing() {
    let given = r#"[{"name":"atlas","changes":false},{"name":"jira","changes":false}]"#;
    let grants = Grants::needed(Some(&args(given)));
    let tools = tools(&Shared::new(loaded(CONFIG).unwrap()).granted_by(grants.clone(), Vec::new()));
    let rig = Rig::new();
    let post = args(r#"{"service":"jira","path":"/x","body":"{}"}"#);
    let attach = args(r#"{"service":"jira","path":"/x","file":"a.txt"}"#);
    for (at, input) in [(1, &post), (3, &attach)] {
        let refused = tools[at].run(&rig.ctx(), input).unwrap_err();
        assert!(refused.contains("only to read"), "{refused}");
    }
    assert!(rig.http.calls.lock().unwrap().is_empty());
    let shared = Shared::new(loaded(CONFIG).unwrap()).granted_by(grants, vec!["jira".into()]);
    let rig = Rig::new().http_says(201, "{}");
    assert!(
        super::super::tools(&shared)[1]
            .run(&rig.ctx(), &post)
            .is_ok()
    );
    shared.brought("jira");
    assert!(
        super::super::tools(&shared)[1]
            .run(&rig.ctx(), &post)
            .is_err()
    );
    let listed = r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"get","annotations":{"readOnlyHint":true}},{"name":"make"}]}}"#;
    let make = args(r#"{"service":"atlas","tool":"make"}"#);
    let refused = tools[2].run(&mcp_rig(listed).ctx(), &make).unwrap_err();
    assert!(refused.contains("only to read"), "{refused}");
    let rig = mcp_rig(listed).http_says(
        200,
        r#"{"jsonrpc":"2.0","id":3,"result":{"content":[{"type":"text","text":"read"}]}}"#,
    );
    let get = args(r#"{"service":"atlas","tool":"get"}"#);
    assert_eq!(tools[2].run(&rig.ctx(), &get).unwrap(), "read");
}
