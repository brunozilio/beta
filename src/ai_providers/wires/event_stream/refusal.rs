use crate::ai_providers::jv::{Jv, parse};
use json::Value;
use sdk::{Kind, Refusal};

pub fn error(kind: &str, given: &Value) -> Refusal {
    let message = [given.text("message"), given.text("Message")]
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or(kind);
    let named = kind.rsplit('#').next().unwrap_or(kind);
    if given.text("reason") == "CONTENT_LENGTH_EXCEEDS_THRESHOLD" || message.contains("too long") {
        return Refusal::new(Kind::TooLong, message);
    }
    let found = match named {
        "AccessDeniedException" | "UnauthorizedException" | "ExpiredTokenException" => {
            Kind::Unauthorized
        }
        "ThrottlingException" | "ServiceUnavailableException" | "InternalServerException" => {
            Kind::Overloaded
        }
        _ => Kind::Provider,
    };
    Refusal::new(found, message)
}

pub fn classify(status: u16, text: &str) -> Refusal {
    let parsed = parse(text).unwrap_or(Value::Object(Vec::new()));
    let found = error(parsed.text("__type"), &parsed);
    if found.kind != Kind::Provider {
        return found;
    }
    match status {
        401 | 403 => Refusal::new(Kind::Unauthorized, text),
        429 | 500..=u16::MAX => Refusal::new(Kind::Overloaded, found.message),
        _ => Refusal::new(Kind::Provider, format!("HTTP {status}: {}", found.message)),
    }
}

#[cfg(test)]
mod tests {
    use super::classify;
    use sdk::{Kind, Refusal};

    #[test]
    fn refusals_are_classified() {
        let throttled = classify(
            429,
            r#"{"__type":"com.amazon.kiro#ThrottlingException","message":"slow"}"#,
        );
        assert_eq!(throttled, Refusal::new(Kind::Overloaded, "slow"));
        let invalid = r#"{"__type":"com.amazon.kiro.runtimeservice#ValidationException","message":"Invalid model ID.","reason":"INVALID_MODEL_ID"}"#;
        assert_eq!(
            classify(400, invalid),
            Refusal::new(Kind::Provider, "HTTP 400: Invalid model ID.")
        );
        let denied = r#"{"__type":"com.amazon.aws.codewhisperer#AccessDeniedException","message":"The bearer token included in the request is invalid."}"#;
        assert_eq!(classify(403, denied).kind, Kind::Unauthorized);
        let long = r#"{"__type":"x#ValidationException","message":"Input is too long.","reason":"CONTENT_LENGTH_EXCEEDS_THRESHOLD"}"#;
        assert_eq!(classify(400, long).kind, Kind::TooLong);
    }
}
