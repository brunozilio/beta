use crate::ai_providers::jv::{Jv, parse};
use json::Value;
use sdk::{Kind, Refusal};

pub fn stream_error(error: &Value) -> Refusal {
    let message = error.text("message");
    let kind = error.text("type");
    if kind == "invalid_request_error" && message.contains("prompt is too long") {
        return Refusal::new(Kind::TooLong, message);
    }
    let kind = match kind {
        "authentication_error" | "permission_error" => Kind::Unauthorized,
        "request_too_large" => Kind::TooLong,
        "overloaded_error" | "rate_limit_error" | "api_error" => Kind::Overloaded,
        _ => Kind::Provider,
    };
    Refusal::new(kind, message)
}

pub fn classify(status: u16, text: &str) -> Refusal {
    let error = parse(text).map(|value| value.at("error").clone());
    if let Some(error) = error.filter(Value::is_object) {
        return stream_error(&error);
    }
    match status {
        401 | 403 => Refusal::new(Kind::Unauthorized, text),
        413 => Refusal::new(Kind::TooLong, text),
        429 | 500..=u16::MAX => Refusal::new(Kind::Overloaded, format!("HTTP {status}")),
        _ => Refusal::new(Kind::Provider, format!("HTTP {status}: {text}")),
    }
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::wires::Wire;
    use crate::ai_providers::wires::messages::classify;
    use crate::ai_providers::wires::testing::{datas, run};
    use sdk::Kind;

    #[test]
    fn error_events_say_what_kind_of_failure_it_was() {
        let kind = |kind: &str, message: &str| {
            let event =
                format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"{message}"}}}}"#);
            run(Wire::Messages, &datas(&[&event])).error.map(|e| e.kind)
        };
        assert_eq!(kind("overloaded_error", "busy"), Some(Kind::Overloaded));
        assert_eq!(
            kind("authentication_error", "bad key"),
            Some(Kind::Unauthorized)
        );
        assert_eq!(
            kind("invalid_request_error", "prompt is too long"),
            Some(Kind::TooLong)
        );
        assert_eq!(
            kind("invalid_request_error", "bad field"),
            Some(Kind::Provider)
        );
    }

    #[test]
    fn refusals_name_their_kind() {
        let refused = |kind: &str, message: &str| {
            format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"{message}"}}}}"#)
        };
        let found = classify(529, &refused("overloaded_error", "Overloaded"));
        assert_eq!(
            (found.kind, found.message.as_str()),
            (Kind::Overloaded, "Overloaded")
        );
        assert_eq!(
            classify(401, &refused("authentication_error", "invalid x-api-key")).kind,
            Kind::Unauthorized
        );
        assert_eq!(
            classify(413, "big"),
            sdk::Refusal::new(Kind::TooLong, "big")
        );
        assert_eq!(
            classify(503, "down"),
            sdk::Refusal::new(Kind::Overloaded, "HTTP 503")
        );
        assert_eq!(
            classify(400, "nope"),
            sdk::Refusal::new(Kind::Provider, "HTTP 400: nope")
        );
    }
}
