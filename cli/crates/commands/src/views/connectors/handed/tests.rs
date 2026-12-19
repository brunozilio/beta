use super::super::catalog::Signin;
use super::super::catalog::testing::find;
use super::{handoff, opened, token};

#[test]
fn sonarqube_is_opened_on_its_own_page_and_takes_the_token_only_from_its_origin() {
    let Signin::Handed(handed) = &find("sonarqube").unwrap().signin else {
        panic!("SonarQube signs in by handing over a token");
    };
    let url = opened(handed, "https://sonar.test/sonar", 64121);
    assert!(url.starts_with("https://sonar.test/sonar/sonarlint/auth?ideName="));
    assert!(url.ends_with("&port=64121"), "{url}");
    let given = handoff(handed, "https://sonar.test/sonar");
    assert_eq!(given.origin, "https://sonar.test");
    assert!(given.told.contains(r#""needsToken":true"#));
    assert!(!given.told.contains("{name}"));
    assert_eq!(
        token(handed, r#"{"token":" squ_1 "}"#),
        Ok("squ_1".to_string())
    );
    assert!(token(handed, r#"{"token":""}"#).is_err());
    assert!(token(handed, "not json").is_err());
}
