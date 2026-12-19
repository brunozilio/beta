use crate::tools::connector::config::load;
use crate::tools::connector::testing::{SIGNED, more, signed_by, signed_tools};
use testkit::{Rig, Shelf, args};

const CALL: &str = r#"{"service":"scanner","path":"/apps?page=0"}"#;

#[test]
fn a_signed_service_is_signed_by_the_plugin_that_knows_its_scheme_and_its_keys_never_show() {
    let rig = Rig::new().http_says(200, "{}");
    signed_tools()[0].run(&rig.ctx(), &args(CALL)).unwrap();
    let calls = rig.http.calls.lock().unwrap();
    let expected = "ECHO GET https://api.scanner.test/apps?page=0 id7:k3y 1700000000123 000102030405060708090a0b0c0d0e0f";
    assert!(
        calls[0]
            .1
            .contains(&("Authorization".into(), expected.into()))
    );
    let config = json::parse(SIGNED).unwrap();
    let services = load(&config, &more(), &Shelf::default()).unwrap();
    assert_eq!(format!("{:?}", services[0].signing), "Some(Signed(echo))");
}

#[test]
fn a_scheme_no_plugin_offers_or_a_key_it_refuses_says_what_to_do() {
    let rig = Rig::new().http_says(200, "{}");
    let unsigned = signed_by(&more(), Vec::new())[0].run(&rig.ctx(), &args(CALL));
    let unsigned = unsigned.unwrap_err();
    assert!(
        unsigned.contains("echo scheme") && unsigned.contains("/plugins install"),
        "{unsigned}"
    );
    let env = more();
    env.set_var("SCAN_KEY", "bad");
    let refused = signed_by(
        &env,
        vec![std::sync::Arc::new(crate::tools::connector::testing::Echo)],
    )[0]
    .run(&rig.ctx(), &args(CALL))
    .unwrap_err();
    assert!(
        refused.contains("scanner could not sign the call: the key is not one"),
        "{refused}"
    );
    env.set_var("SCAN_KEY", "");
    let missing = load(&json::parse(SIGNED).unwrap(), &env, &Shelf::default()).unwrap();
    assert!(missing[0].headers.clone().unwrap_err().contains("SCAN_KEY"));
    assert!(rig.http.calls.lock().unwrap().is_empty());
}

#[test]
fn an_answer_loses_the_spaces_of_its_json_but_none_inside_its_strings() {
    use super::trimmed;
    let pretty = "{\n  \"key\": \"SIS-1\",\n  \"summary\": \"a \\\" b  c\",\n  \"id\": 12345678901234567890\n}";
    assert_eq!(
        trimmed(pretty),
        "{\"key\":\"SIS-1\",\"summary\":\"a \\\" b  c\",\"id\":12345678901234567890}"
    );
    assert_eq!(
        trimmed("not json:  kept   as is"),
        "not json:  kept   as is"
    );
}

#[test]
fn a_long_answer_is_cut_and_says_how_to_ask_for_less() {
    use super::trimmed;
    let long = format!("[{}]", vec!["\"item\""; 3_000].join(", "));
    let cut = trimmed(&long);
    assert!(cut.chars().count() < 9_000);
    assert!(cut.contains("ask for fewer fields or a smaller page"));
}

#[test]
fn a_path_goes_to_the_base_of_its_longest_route_and_only_on_a_whole_segment() {
    let config = json::parse(
        r#"{"connectors":[{"name":"atlassian","url":"https://api.test/ex/jira/a1",
        "routes":{"/wiki":"https://api.test/ex/confluence/a1","/wiki/api/v2":"https://v2.test/a1"}}]}"#,
    )
    .unwrap();
    let services = load(&config, &more(), &Shelf::default()).unwrap();
    let at = |path: &str| super::address(&services[0], path).unwrap();
    assert_eq!(
        at("/rest/api/2/myself"),
        "https://api.test/ex/jira/a1/rest/api/2/myself"
    );
    assert_eq!(at("/wiki"), "https://api.test/ex/confluence/a1/wiki");
    assert_eq!(
        at("/wiki?limit=1"),
        "https://api.test/ex/confluence/a1/wiki?limit=1"
    );
    assert_eq!(
        at("/wiki/rest/api/space"),
        "https://api.test/ex/confluence/a1/wiki/rest/api/space"
    );
    assert_eq!(
        at("/wiki/api/v2/pages"),
        "https://v2.test/a1/wiki/api/v2/pages"
    );
    assert_eq!(at("/wikiX/a"), "https://api.test/ex/jira/a1/wikiX/a");
}

#[test]
fn a_routed_call_is_sent_and_signed_at_the_routed_address() {
    let config = json::parse(
        r#"{"connectors":[{"name":"scanner","url":"https://api.scanner.test","scheme":"echo",
        "user":"SCAN_ID","token":"SCAN_KEY","routes":{"/wiki":"https://wiki.scanner.test"}}]}"#,
    )
    .unwrap();
    let services = load(&config, &more(), &Shelf::default()).unwrap();
    let shared =
        crate::tools::connector::Shared::new(services).signed_by(vec![std::sync::Arc::new(
            crate::tools::connector::testing::Echo,
        )]);
    let rig = Rig::new().http_says(200, "{}");
    let input = args(r#"{"service":"scanner","path":"/wiki/pages"}"#);
    crate::tools::connector::tools(&shared)[0]
        .run(&rig.ctx(), &input)
        .unwrap();
    let calls = rig.http.calls.lock().unwrap();
    assert_eq!(calls[0].0, "https://wiki.scanner.test/wiki/pages");
    let signed = calls[0].1.iter().find(|(name, _)| name == "Authorization");
    let signed = signed.map(|(_, value)| value.as_str()).unwrap_or("");
    assert!(
        signed.starts_with("ECHO GET https://wiki.scanner.test/wiki/pages "),
        "{signed}"
    );
}
