use super::{Served, request};
use browser::relayed::Elsewhere;
use builtin::store::Personal;
use json::Value;
use std::sync::Mutex;

#[test]
fn a_person_left_without_tools_by_a_missing_sandbox_is_still_told_why() {
    let person = Personal {
        id: "p".to_string(),
        folder: "/tmp/p".to_string(),
        providers: false,
        tools: false,
        shared: false,
        manages: false,
    };
    assert!(super::unsandboxed(Some(&person), false));
    assert!(!super::unsandboxed(Some(&person), true));
    assert!(!super::unsandboxed(None, false));
}

#[test]
fn without_a_sandbox_the_browser_on_the_server_says_why() {
    let served = Served {
        sandbox: None,
        running: Mutex::new(None),
    };
    let answer = served.call("tabs_context_mcp", &Value::Null, &|| false);
    assert!(answer.unwrap().unwrap_err().contains("needs the sandbox"));
    assert_eq!(
        request("navigate", &Value::Null),
        r#"{"name":"navigate","input":null}"#
    );
}
