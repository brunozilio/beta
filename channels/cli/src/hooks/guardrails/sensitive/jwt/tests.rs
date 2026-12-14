use super::token;

fn jwt(claims: &str) -> String {
    let head = encoding::base64::encode_url(br#"{"alg":"RS256","typ":"JWT"}"#);
    let body = encoding::base64::encode_url(claims.as_bytes());
    format!("{head}.{body}.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c")
}

#[test]
fn a_token_issued_by_a_real_service_or_a_service_role_key_is_found() {
    for claims in [
        r#"{"iss":"https://acme.auth0.com/","sub":"auth0|1","exp":1999999999}"#,
        r#"{"iss":"https://cognito-idp.us-east-1.amazonaws.com/us-east-1_x"}"#,
        r#"{"aud":"https://api.acme.io","sub":"1"}"#,
        r#"{"iss":"supabase","role":"service_role"}"#,
        r#"{"iss":"my-app","sub":"8f3a2c"}"#,
        r#"{"sub":"8f3a2c","exp":1999999999}"#,
    ] {
        let found = token(&format!("Authorization: Bearer {}", jwt(claims)));
        assert_eq!(
            found.map(|each| each.label),
            Some("JSON Web Token"),
            "{claims}"
        );
    }
}

#[test]
fn example_local_and_test_tokens_pass() {
    let classic = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
    assert!(token(classic).is_none());
    for claims in [
        r#"{"iss":"http://localhost:8080/realms/dev"}"#,
        r#"{"iss":"https://localhost:8443"}"#,
        r#"{"iss":"https://auth.example.com"}"#,
        r#"{"iss":"https://auth.test-env.acme.io"}"#,
        r#"{"iss":"https://keycloak.local/realms/x"}"#,
        r#"{"iss":"supabase","role":"anon"}"#,
        r#"{"sub":"42","name":"Test User"}"#,
        r#"{"iss":"https://acme.auth0.com/","email":"dev@example.com"}"#,
    ] {
        assert!(token(&jwt(claims)).is_none(), "{claims}");
    }
}

#[test]
fn a_token_without_an_issuer_says_so() {
    let found = token(&jwt(r#"{"sub":"8f3a2c"}"#)).unwrap();
    assert!(found.shown.ends_with("no issuer)"), "{}", found.shown);
}

#[test]
fn the_shown_form_names_the_issuer_and_never_the_token() {
    let text = jwt(r#"{"iss":"https://acme.auth0.com/"}"#);
    let found = token(&text).unwrap();
    assert!(found.shown.contains("issued by acme.auth0.com"));
    assert!(!found.shown.contains(&text[4..20]));
}
