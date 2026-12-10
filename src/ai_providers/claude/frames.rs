use crate::ai_providers::jv::Jv;
use crate::ai_providers::wires::messages;
use sdk::{Kind, Refusal};

pub fn refused(status: u16, text: &str) -> Refusal {
    let found = messages::classify(status, text);
    let side = crate::ai_providers::jv::parse(text)
        .is_some_and(|value| value.at("error").text("type") == "permission_error");
    if side {
        Refusal::new(Kind::Provider, found.message)
    } else {
        found
    }
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::claude::Claude;
    use crate::ai_providers::support::host::classified;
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
            said(403, "\"blocked\""),
            Refusal::new(Kind::Unauthorized, "\"blocked\"")
        );
        assert_eq!(said(401, "{}"), Refusal::new(Kind::Unauthorized, "{}"));
        let headers = vec![("retry-after-ms".to_string(), "150".to_string())];
        let waited = classified(&Claude, 429, &refused("rate_limit_error", "wait"), &headers);
        assert_eq!(
            (waited.kind, waited.retry_after_ms),
            (Kind::Overloaded, Some(150))
        );
    }
}
