use super::*;

#[test]
fn a_request_header_is_hidden_unless_it_is_known_to_be_harmless() {
    assert_eq!(request_header("Authorization", "Bearer abc"), HIDDEN);
    assert_eq!(request_header("X-Figma-Token", "figd_1"), HIDDEN);
    assert_eq!(request_header("DD-API-KEY", "k"), HIDDEN);
    assert_eq!(request_header("x-honeycomb-team", "hcaik_01"), HIDDEN);
    for (name, value) in [
        ("Content-Type", "application/json"),
        ("accept", "text/event-stream"),
        ("User-Agent", "demo/1"),
        ("content-length", "22"),
        ("Host", "api.example"),
    ] {
        assert_eq!(request_header(name, value), value, "{name}");
    }
}

#[test]
fn a_response_header_is_hidden_when_its_name_says_it_holds_a_credential() {
    assert_eq!(response_header("x-amzn-session-token", "t"), HIDDEN);
    assert_eq!(response_header("retry-after", "30"), "30");
    assert_eq!(response_header("x-request-id", "req_1"), "req_1");
}

#[test]
fn a_redirect_address_in_a_response_loses_its_secret_values() {
    assert_eq!(
        response_header("Location", "https://app.example/cb?code=abc123&state=s"),
        "https://app.example/cb?code=[hidden]&state=s"
    );
    assert_eq!(
        response_header("location", "/cb#access_token=gho_x&token_type=bearer"),
        "/cb#access_token=[hidden]&token_type=bearer"
    );
}

#[test]
fn cookies_keep_their_names_and_attributes_and_lose_their_values() {
    assert_eq!(
        request_header("Cookie", "figma.session=s1; locale=en"),
        "figma.session=[hidden]; locale=[hidden]"
    );
    assert_eq!(
        response_header(
            "set-cookie",
            "figma.session=BAh7; domain=.figma.com; path=/; HttpOnly"
        ),
        "figma.session=[hidden]; domain=.figma.com; path=/; HttpOnly"
    );
    assert_eq!(request_header("Cookie", ""), "");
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

#[test]
fn an_address_hides_a_signature_and_the_secrets_of_a_fragment_without_a_query() {
    assert_eq!(
        url("https://acct.blob.core.windows.net/c/b?sv=2022-11-02&sr=b&sig=AbC%2Fd&se=2026"),
        "https://acct.blob.core.windows.net/c/b?sv=2022-11-02&sr=b&sig=[hidden]&se=2026"
    );
    assert_eq!(
        url("https://app.example/cb#access_token=gho_x&state=s"),
        "https://app.example/cb#access_token=[hidden]&state=s"
    );
    assert_eq!(
        url("https://app.example/cb?state=s#id_token=eyJ"),
        "https://app.example/cb?state=s#id_token=[hidden]"
    );
    assert_eq!(
        url("https://app.example/docs#intro"),
        "https://app.example/docs#intro"
    );
}

#[test]
fn a_form_body_is_still_a_form_with_a_line_break_around_it() {
    assert_eq!(
        body(b"access_token=gho_x&token_type=bearer\n"),
        "access_token=[hidden]&token_type=bearer"
    );
    assert_eq!(body(b"\n access_token=gho_x\n"), "access_token=[hidden]");
    assert_eq!(body(b""), "");
}

#[test]
fn a_secret_key_hides_its_value_whatever_its_type() {
    assert_eq!(
        body(br#"{"api_keys":["sk-1","sk-2"],"n":1}"#),
        r#"{"api_keys":"[hidden]","n":1}"#
    );
    assert_eq!(
        body(br#"{"credentials":{"value":"s3cr3t","more":[{"a":"}"}]},"id":"x"}"#),
        r#"{"credentials":"[hidden]","id":"x"}"#
    );
    assert_eq!(
        body(br#"{"id":"x","api_keys":["sk-1","sk-"#),
        r#"{"id":"x","api_keys":"[hidden]""#
    );
}

#[test]
fn a_name_that_only_describes_a_secret_keeps_its_value() {
    assert_eq!(
        body(b"access_token=a&refresh_token=r&id_token=i&sig=s&token_type=bearer&expires_in=3600"),
        "access_token=[hidden]&refresh_token=[hidden]&id_token=[hidden]&sig=[hidden]&token_type=bearer&expires_in=3600"
    );
    assert_eq!(
        body(br#"{"token_endpoint":"https://id.example/token","token_type":"Bearer","refresh_token_expires_in":86400,"access_token":"t"}"#),
        r#"{"token_endpoint":"https://id.example/token","token_type":"Bearer","refresh_token_expires_in":86400,"access_token":"[hidden]"}"#
    );
}

#[test]
fn the_codes_of_a_device_sign_in_are_hidden_while_the_rest_of_it_is_kept() {
    assert_eq!(
        body(br#"{"device_code":"d-1","user_code":"WDJB-MJHT","verification_uri":"https://id.example/device","interval":5}"#),
        r#"{"device_code":"[hidden]","user_code":"[hidden]","verification_uri":"https://id.example/device","interval":5}"#
    );
    assert_eq!(
        body(b"grant_type=device&device_code=d-1"),
        "grant_type=device&device_code=[hidden]"
    );
    assert_eq!(
        url("https://id.example/device?user_code=WDJB-MJHT"),
        "https://id.example/device?user_code=[hidden]"
    );
}
