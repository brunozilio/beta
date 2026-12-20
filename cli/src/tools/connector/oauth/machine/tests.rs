use super::*;
use testkit::ScriptedHttp;

const TOKEN: &str = r#"{"access_token":"m2m","expires_in":600}"#;

fn sent(http: &ScriptedHttp, at: usize) -> (String, Vec<(String, String)>, String) {
    http.calls.lock().unwrap()[at].clone()
}

#[test]
fn client_credentials_with_a_secret_go_in_basic_and_ask_for_the_resource_and_scopes() {
    let http = ScriptedHttp::default();
    http.says(200, TOKEN, &[]);
    let machine = Machine::Credentials(Credentials {
        client_id: "svc".to_string(),
        client_secret: "s:3".to_string(),
        scope: "read".to_string(),
        token_url: "https://as.test/token".to_string(),
        ..Credentials::default()
    });
    let held = Grant {
        scope: "write".to_string(),
        ..Grant::default()
    };
    let grant = issued(&http, &machine, "https://mcp.test/mcp", &held, 1_000).unwrap();
    assert_eq!((grant.access.as_str(), grant.expires_ms), ("m2m", 601_000));
    assert_eq!(grant.scope, "write");
    let (url, headers, body) = sent(&http, 0);
    assert_eq!(url, "https://as.test/token");
    let basic = encoding::base64::encode(b"svc:s%3A3");
    assert!(headers.contains(&("Authorization".into(), format!("Basic {basic}"))));
    assert_eq!(
        body,
        "grant_type=client_credentials&resource=https%3A%2F%2Fmcp.test%2Fmcp&scope=read+write"
    );
}

#[test]
fn a_signed_assertion_is_sent_instead_of_a_secret_and_the_token_address_is_discovered() {
    let http = ScriptedHttp::default();
    http.says(404, "", &[]);
    http.says(404, "", &[]);
    http.says(404, "", &[]);
    http.says(
        200,
        r#"{"issuer":"https://mcp.test","token_endpoint":"https://mcp.test/token"}"#,
        &[],
    );
    http.says(200, TOKEN, &[]);
    let machine = Machine::Credentials(Credentials {
        client_id: "svc".to_string(),
        assertion: "eyJ.jwt.sig".to_string(),
        ..Credentials::default()
    });
    issued(
        &http,
        &machine,
        "https://mcp.test/mcp",
        &Grant::default(),
        0,
    )
    .unwrap();
    let (url, headers, body) = sent(&http, 4);
    assert_eq!(url, "https://mcp.test/token");
    assert!(!headers.iter().any(|(name, _)| name == "Authorization"));
    assert!(body.contains(
        "client_assertion_type=urn%3Aietf%3Aparams%3Aoauth%3Aclient-assertion-type%3Ajwt-bearer"
    ));
    assert!(body.contains("client_assertion=eyJ.jwt.sig") && body.contains("client_id=svc"));
}

fn enterprise_machine() -> Machine {
    Machine::Enterprise(Enterprise {
        id_token: "id.tok.en".to_string(),
        idp_token_url: "https://idp.test/token".to_string(),
        idp_client_id: "demo-at-idp".to_string(),
        client_id: "demo-at-as".to_string(),
        token_url: "https://as.test/token".to_string(),
        issuer: "https://as.test".to_string(),
        ..Enterprise::default()
    })
}

#[test]
fn the_enterprise_flow_trades_the_id_token_for_a_grant_and_the_grant_for_a_token() {
    let http = ScriptedHttp::default();
    http.says(
            200,
            r#"{"access_token":"jag","issued_token_type":"urn:ietf:params:oauth:token-type:id-jag","token_type":"N_A"}"#,
            &[],
        );
    http.says(200, TOKEN, &[]);
    let grant = issued(
        &http,
        &enterprise_machine(),
        "https://mcp.test/mcp",
        &Grant::default(),
        0,
    )
    .unwrap();
    assert_eq!(grant.access, "m2m");
    let (url, _, body) = sent(&http, 0);
    assert_eq!(url, "https://idp.test/token");
    for part in [
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange",
        "requested_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aid-jag",
        "audience=https%3A%2F%2Fas.test",
        "subject_token=id.tok.en",
        "subject_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aid_token",
        "client_id=demo-at-idp",
    ] {
        assert!(body.contains(part), "{part} in {body}");
    }
    let (url, _, body) = sent(&http, 1);
    assert_eq!(url, "https://as.test/token");
    assert!(body.starts_with(
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=jag"
    ));
    assert!(body.contains("client_id=demo-at-as"));
}

#[test]
fn a_refused_exchange_says_to_sign_in_to_the_identity_provider_again() {
    let http = ScriptedHttp::default();
    http.says(
        400,
        r#"{"error":"invalid_grant","error_description":"token expired"}"#,
        &[],
    );
    let error = issued(
        &http,
        &enterprise_machine(),
        "https://mcp.test/mcp",
        &Grant::default(),
        0,
    )
    .unwrap_err();
    assert!(error.contains("token expired") && error.contains("fresh ID token"));
    assert_eq!(http.calls.lock().unwrap().len(), 1);
}

#[test]
fn a_discovered_token_address_on_another_host_never_gets_the_client_secret() {
    let http = ScriptedHttp::default();
    http.says(404, "", &[]);
    http.says(
        200,
        r#"{"authorization_servers":["https://elsewhere.test"]}"#,
        &[],
    );
    http.says(
        200,
        r#"{"issuer":"https://elsewhere.test","token_endpoint":"https://elsewhere.test/token"}"#,
        &[],
    );
    http.says(200, TOKEN, &[]);
    let machine = Machine::Credentials(Credentials {
        client_id: "svc".to_string(),
        client_secret: "secret".to_string(),
        ..Credentials::default()
    });
    let error = issued(
        &http,
        &machine,
        "https://mcp.test/mcp",
        &Grant::default(),
        0,
    )
    .unwrap_err();
    assert!(error.contains("set token_url"), "{error}");
    let calls = http.calls.lock().unwrap();
    assert!(calls.iter().all(|(url, _, _)| !url.ends_with("/token")));
}

#[test]
fn an_enterprise_token_address_found_elsewhere_than_the_configured_issuer_is_refused() {
    let http = ScriptedHttp::default();
    http.says(404, "", &[]);
    http.says(200, r#"{"authorization_servers":["https://as.test"]}"#, &[]);
    http.says(
        200,
        r#"{"issuer":"https://as.test","token_endpoint":"https://other.test/token"}"#,
        &[],
    );
    let Machine::Enterprise(mut held) = enterprise_machine() else {
        unreachable!()
    };
    held.token_url = String::new();
    let machine = Machine::Enterprise(held);
    let error = issued(
        &http,
        &machine,
        "https://mcp.test/mcp",
        &Grant::default(),
        0,
    )
    .unwrap_err();
    assert!(error.contains("set token_url"), "{error}");
    assert_eq!(http.calls.lock().unwrap().len(), 3);
}
