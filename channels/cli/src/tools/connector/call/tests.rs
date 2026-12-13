use crate::tools::connector::testing::{get, loaded, mcp_rig, offered_tools};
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
