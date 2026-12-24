use super::{Served, request};
use browser::relayed::Elsewhere;
use builtin::store::Personal;
use json::Value;
use std::sync::Mutex;

#[test]
fn the_owner_of_the_server_is_offered_the_station_in_served_sessions_only() {
    use crate::app::phone::Started;
    assert!(super::runs_the_server(None, Started::Phone, true));
    assert!(!super::runs_the_server(None, Started::Phone, false));
    assert!(!super::runs_the_server(None, Started::Terminal, true));
    let person = Personal::default();
    assert!(!super::runs_the_server(Some(&person), Started::Phone, true));
}

#[test]
fn a_station_that_never_comes_up_ends_instead_of_serving() {
    use super::serving::waited;
    use std::time::Duration;
    let failed = waited("screen", Duration::ZERO, &|| false);
    assert!(failed.unwrap_err().contains("screen"));
    assert!(waited("screen", Duration::ZERO, &|| true).is_ok());
}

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
