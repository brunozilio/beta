use crate::ai_providers::jv::{Jv, parse};
use json::Value;
use sdk::{Kind, Refusal};

pub(super) fn failed_answer(error: &Value) -> String {
    match error.text("message") {
        "" => "the model failed without saying why".to_string(),
        message => message.to_string(),
    }
}

pub fn classify(status: u16, text: &str) -> Refusal {
    let reason = match parse(text) {
        Some(parsed) if parsed.at("error").is_object() => failed_answer(parsed.at("error")),
        _ => text.to_string(),
    };
    if status == 401 || status == 403 {
        return Refusal::new(Kind::Unauthorized, reason);
    }
    if status == 413 || reason.contains("context length") || reason.contains("context_length") {
        return Refusal::new(Kind::TooLong, reason);
    }
    if status == 429 || status >= 500 {
        return Refusal::new(Kind::Overloaded, reason);
    }
    Refusal::new(Kind::Provider, reason)
}

#[cfg(test)]
mod tests {
    use super::classify;
    use sdk::{Kind, Refusal};

    #[test]
    fn statuses_say_what_kind_of_failure_it_was() {
        assert_eq!(classify(401, "{}").kind, Kind::Unauthorized);
        assert_eq!(classify(403, "no").kind, Kind::Unauthorized);
        assert_eq!(classify(413, "big").kind, Kind::TooLong);
        let long = r#"{"error":{"message":"This model's maximum context length is 8192 tokens"}}"#;
        assert_eq!(classify(400, long).kind, Kind::TooLong);
        let exceeded = classify(400, r#"{"error":{"message":"context length exceeded"}}"#);
        assert_eq!(
            exceeded,
            Refusal::new(Kind::TooLong, "context length exceeded")
        );
        assert_eq!(classify(502, "starting").kind, Kind::Overloaded);
        assert_eq!(classify(429, "slow down").kind, Kind::Overloaded);
        let unknown = classify(400, r#"{"error":{"message":"unknown field"}}"#);
        assert_eq!(unknown, Refusal::new(Kind::Provider, "unknown field"));
    }
}
