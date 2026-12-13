use super::*;

#[test]
fn a_credential_header_is_hidden_and_a_plain_one_is_kept() {
    assert_eq!(header("Authorization", "Bearer abc"), HIDDEN);
    assert_eq!(header("X-Figma-Token", "figd_1"), HIDDEN);
    assert_eq!(header("DD-API-KEY", "k"), HIDDEN);
    assert_eq!(
        header("Content-Type", "application/json"),
        "application/json"
    );
}

#[test]
fn cookies_keep_their_names_and_attributes_and_lose_their_values() {
    assert_eq!(
        header("Cookie", "figma.session=s1; locale=en"),
        "figma.session=[hidden]; locale=[hidden]"
    );
    assert_eq!(
        header(
            "set-cookie",
            "figma.session=BAh7; domain=.figma.com; path=/; HttpOnly"
        ),
        "figma.session=[hidden]; domain=.figma.com; path=/; HttpOnly"
    );
    assert_eq!(header("Cookie", ""), "");
}

#[test]
fn an_address_hides_its_user_and_its_secret_query_values() {
    assert_eq!(
        url("https://me:pw@host.io/a?fuid=7&access_token=t&code=c"),
        "https://[hidden]@host.io/a?fuid=7&access_token=[hidden]&code=[hidden]"
    );
    assert_eq!(
        url("https://www.figma.com/api/session/app_auth"),
        "https://www.figma.com/api/session/app_auth"
    );
}

#[test]
fn a_json_body_hides_the_values_of_secret_keys_even_when_cut() {
    let whole = br#"{"meta":{"id":"abc","g_secret":"g1"},"access_token": "t","expires_in":3600}"#;
    assert_eq!(
        body(whole),
        r#"{"meta":{"id":"abc","g_secret":"[hidden]"},"access_token": "[hidden]","expires_in":3600}"#
    );
    assert_eq!(
        body(br#"{"refresh_token":"r1","api_key":123456,"name":"a \"q\" b"}"#),
        r#"{"refresh_token":"[hidden]","api_key":"[hidden]","name":"a \"q\" b"}"#
    );
    assert_eq!(
        body(br#"{"id":"x","client_secret":"half"#),
        r#"{"id":"x","client_secret":"[hidden]""#
    );
    assert_eq!(body(br#"["token","x"]"#), r#"["token","x"]"#);
    assert_eq!(
        body(br#"{"grantor_session_id":null}"#),
        r#"{"grantor_session_id":null}"#
    );
}

#[test]
fn a_form_body_hides_its_secret_values_and_text_stays_readable() {
    assert_eq!(
        body(b"grant_type=refresh_token&refresh_token=r1&client_id=c"),
        "grant_type=refresh_token&refresh_token=[hidden]&client_id=c"
    );
    assert_eq!(
        body(b"<html>\n\x07blocked</html>"),
        "<html>\n?blocked</html>"
    );
}
