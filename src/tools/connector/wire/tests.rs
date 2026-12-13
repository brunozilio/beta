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
