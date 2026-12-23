use super::{Served, request};
use browser::relayed::Elsewhere;
use json::Value;
use std::sync::Mutex;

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
