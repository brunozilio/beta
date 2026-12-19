use crate::tools::connector::testing::offered_tools;
use testkit::{Rig, args};

#[test]
fn post_sends_valid_json_and_is_not_read_only() {
    let rig = Rig::new().http_says(201, r#"{"key":"T-9"}"#);
    let tools = offered_tools();
    assert!(tools[0].read_only() && !tools[1].read_only() && !tools[2].read_only());
    let bad = args(r#"{"service":"jira","path":"/x","body":"{not json"}"#);
    assert!(
        tools[1]
            .run(&rig.ctx(), &bad)
            .unwrap_err()
            .contains("not valid JSON")
    );
    let good = args(r#"{"service":"jira","path":"/x","body":"{\"name\":\"a\"}"}"#);
    assert_eq!(tools[1].run(&rig.ctx(), &good).unwrap(), r#"{"key":"T-9"}"#);
    let calls = rig.http.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].2, r#"{"name":"a"}"#);
}

#[test]
fn a_change_can_be_sent_as_put_and_another_method_is_refused() {
    let rig = Rig::new().http_says(204, "");
    let tools = offered_tools();
    let put =
        args(r#"{"service":"jira","path":"/rest/api/2/issue/ABC-1","body":"{}","method":"PUT"}"#);
    assert_eq!(tools[1].run(&rig.ctx(), &put).unwrap(), "(empty answer)");
    let calls = rig.http.calls.lock().unwrap();
    assert_eq!(calls[0].2, "PUT {}");
    let patch = args(r#"{"service":"jira","path":"/x","body":"{}","method":"DELETE"}"#);
    assert!(
        tools[1]
            .run(&rig.ctx(), &patch)
            .unwrap_err()
            .contains("POST or PUT")
    );
}
