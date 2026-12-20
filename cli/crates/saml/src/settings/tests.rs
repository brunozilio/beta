use super::Settings;

fn read(text: &str) -> Result<Settings, String> {
    Settings::read(&json::parse(text).unwrap())
}

#[test]
fn a_few_lines_are_enough() {
    let given = r#"{"saml":{"metadata":"https://id.acme.com/metadata","groups":"memberOf"},"roles":{"devs":"operator"}}"#;
    let settings = read(given).unwrap();
    assert_eq!(settings.metadata, "https://id.acme.com/metadata");
    assert_eq!(settings.groups.as_deref(), Some("memberOf"));
    assert_eq!(settings.entity, None);
    let file = given.replace("https://id.acme.com/metadata", "/etc/acme/metadata.xml");
    assert!(read(&file).is_ok());
}

#[test]
fn settings_that_cannot_work_are_refused_with_what_to_change() {
    for (given, told) in [
        (r#"{"saml":{},"everyone":"viewer"}"#, "metadata is missing"),
        (
            r#"{"saml":{"metadata":"http://id.acme.com/m"},"everyone":"viewer"}"#,
            "https://",
        ),
        (
            r#"{"saml":{"metadata":"m.xml"},"everyone":"viewer"}"#,
            "whole path",
        ),
        (r#"{"saml":{"metadata":"/m.xml"}}"#, "nobody"),
        (
            r#"{"saml":{"metadata":"/m.xml"},"issuer":"https://a","everyone":"viewer"}"#,
            "both",
        ),
    ] {
        let problem = read(given).unwrap_err();
        assert!(problem.contains(told), "{problem}");
    }
}
