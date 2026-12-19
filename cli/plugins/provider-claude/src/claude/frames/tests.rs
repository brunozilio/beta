use crate::claude::Claude;
use builtin::ai_providers::support::host::classified;
use sdk::{Kind, Refusal};

#[test]
fn a_refused_side_call_tells_what_the_provider_said_and_only_a_lost_session_asks_to_sign_in() {
    let refused = |kind: &str, message: &str| {
        format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"{message}"}}}}"#)
    };
    let said = |status: u16, body: &str| classified(&Claude, status, body, &[]);
    assert_eq!(
        said(
            403,
            &refused(
                "permission_error",
                "OAuth token does not meet scope requirement user:profile"
            )
        ),
        Refusal::new(
            Kind::Provider,
            "OAuth token does not meet scope requirement user:profile"
        )
    );
    assert_eq!(
        said(403, &refused("authentication_error", "token revoked")),
        Refusal::new(Kind::Unauthorized, "token revoked")
    );
    assert_eq!(
        said(429, &refused("rate_limit_error", "slow down")),
        Refusal::new(Kind::Overloaded, "slow down")
    );
    assert_eq!(
        said(
            403,
            &refused("permission_error", "OAuth token has been revoked.")
        ),
        Refusal::new(Kind::Unauthorized, "OAuth token has been revoked.")
    );
    assert_eq!(said(403, "").kind, Kind::Unauthorized);
    assert_eq!(said(401, "{}"), Refusal::new(Kind::Unauthorized, "{}"));
    let headers = vec![("retry-after-ms".to_string(), "150".to_string())];
    let waited = classified(&Claude, 429, &refused("rate_limit_error", "wait"), &headers);
    assert_eq!(
        (waited.kind, waited.retry_after_ms),
        (Kind::Overloaded, Some(150))
    );
}
