use super::Settings;
use access::Role;

fn read(text: &str) -> Result<Settings, String> {
    let secret = |name: &str| (name == "SSO_SECRET").then(|| "s3cret".to_string());
    Settings::read(&json::parse(text).unwrap(), &secret)
}

const GIVEN: &str = r#"{"issuer":"https://login.acme.com/","client":"agents","secret":"SSO_SECRET","roles":{"devs":"operator","leads":"admin","all":"viewer"}}"#;

#[test]
fn the_highest_role_of_a_person_s_groups_is_theirs() {
    let settings = read(GIVEN).unwrap();
    assert_eq!(settings.issuer, "https://login.acme.com");
    assert_eq!(settings.secret, "s3cret");
    let role = |groups: &[&str]| {
        let groups: Vec<String> = groups.iter().map(|each| each.to_string()).collect();
        settings.grants.role(&groups)
    };
    assert_eq!(role(&["all", "devs"]), Some(Role::Operator));
    assert_eq!(role(&["leads", "all"]), Some(Role::Admin));
    assert_eq!(role(&["sales"]), None);
}

#[test]
fn settings_that_would_let_the_wrong_people_in_are_refused() {
    for (from, to, told) in [
        (
            "https://login.acme.com/",
            "http://login.acme.com",
            "https://",
        ),
        ("SSO_SECRET", "OTHER", "OTHER"),
        ("\"admin\"", "\"owner\"", "owner"),
        ("\"admin\"", "\"boss\"", "boss"),
        (
            "{\"devs\":\"operator\",\"leads\":\"admin\",\"all\":\"viewer\"}",
            "{}",
            "nobody",
        ),
        ("\"client\":\"agents\",", "", "client"),
        ("\"client\"", "\"hours\":99,\"client\"", "hours"),
    ] {
        let problem = read(&GIVEN.replace(from, to)).unwrap_err();
        assert!(problem.contains(told), "{problem}");
    }
}
