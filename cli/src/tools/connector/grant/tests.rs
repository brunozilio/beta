use super::*;
use testkit::{Rig, Shelf};

fn grant() -> Grant {
    Grant {
        access: "old".to_string(),
        refresh: "again".to_string(),
        expires_ms: 5_000,
        token_url: "https://as.test/token".to_string(),
        client_id: "c1".to_string(),
        client_secret: String::new(),
        scope: "read".to_string(),
    }
}

#[test]
fn a_grant_is_kept_by_connector_name_read_back_and_removed() {
    let vault = Shelf::default();
    assert_eq!(of(&vault, "docs"), Ok(None));
    keep(&vault, "docs", Some(&grant())).unwrap();
    keep(&vault, "wiki", Some(&Grant::default())).unwrap();
    assert_eq!(of(&vault, "docs"), Ok(Some(grant())));
    keep(&vault, "docs", None).unwrap();
    assert_eq!(of(&vault, "docs"), Ok(None));
    assert!(of(&vault, "wiki").unwrap().is_some());
    assert!(!format!("{:?}", grant()).contains("old"));
}

#[test]
fn a_grant_near_its_end_is_renewed_and_keeps_the_refresh_token_when_none_comes_back() {
    assert!(stale(&grant(), 0) && !stale(&grant(), -100_000));
    assert!(!stale(&Grant::default(), 9_000_000));
    let rig = Rig::new().http_says(200, r#"{"access_token":"new","expires_in":3600}"#);
    let fresh = renewed(&rig.http, &grant(), 10_000).unwrap();
    assert_eq!(
        (fresh.access.as_str(), fresh.refresh.as_str()),
        ("new", "again")
    );
    assert_eq!(fresh.expires_ms, 3_610_000);
    let calls = rig.http.calls.lock().unwrap();
    assert_eq!(calls[0].0, "https://as.test/token");
    assert!(calls[0].2.contains("grant_type=refresh_token") && calls[0].2.contains("client_id=c1"));
}

#[test]
fn a_refused_renewal_says_why() {
    let rig = Rig::new().http_says(400, r#"{"error":"invalid_grant"}"#);
    let error = renewed(&rig.http, &grant(), 0).unwrap_err();
    assert!(error.contains("invalid_grant"));
    assert!(tokens("<html>", 0, &grant()).is_err());
}
