use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::{Step, fail};
use json::Value;
use sdk::{Kind, Refusal};

pub fn failure(error: &Value) -> Refusal {
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("the response failed");
    let code = error
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or_else(|| error.text("type"));
    let kind = match code {
        "rate_limit_exceeded" | "usage_limit_reached" | "server_error" | "server_is_overloaded" => {
            Kind::Overloaded
        }
        "context_length_exceeded" => Kind::TooLong,
        "invalid_api_key" | "token_expired" => Kind::Unauthorized,
        _ => Kind::Provider,
    };
    Refusal::new(kind, message)
}

pub(super) fn fail_with<T>(error: &Value) -> Step<T> {
    let found = failure(error);
    fail(found.kind, found.message)
}

pub fn classify(status: u16, text: &str) -> Refusal {
    let parsed = parse(text);
    let error = parsed.as_ref().map(|value| {
        if value.at("error").is_object() {
            value.at("error")
        } else {
            value
        }
    });
    if status == 401 || status == 403 {
        return Refusal::new(Kind::Unauthorized, text);
    }
    let overloaded = status == 429 || status >= 500;
    if let Some(error) =
        error.filter(|error| error.get("message").is_some_and(|m| m.as_str().is_some()))
    {
        let found = failure(error);
        return if found.kind == Kind::Provider && overloaded {
            Refusal::new(Kind::Overloaded, found.message)
        } else {
            found
        };
    }
    if overloaded {
        return Refusal::new(Kind::Overloaded, format!("HTTP {status}"));
    }
    Refusal::new(Kind::Provider, format!("HTTP {status}: {text}"))
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::wires::Wire;
    use crate::ai_providers::wires::responses::classify;
    use crate::ai_providers::wires::testing::{datas, run};
    use sdk::{Kind, Refusal};

    #[test]
    fn failures_say_what_kind_of_failure_it_was() {
        let failed = |code: &str| {
            let event = format!(
                r#"{{"type":"response.failed","response":{{"error":{{"code":"{code}","message":"m"}}}}}}"#
            );
            run(Wire::Responses, &datas(&[&event]))
                .error
                .map(|e| e.kind)
        };
        assert_eq!(failed("rate_limit_exceeded"), Some(Kind::Overloaded));
        assert_eq!(failed("context_length_exceeded"), Some(Kind::TooLong));
        assert_eq!(failed("invalid_api_key"), Some(Kind::Unauthorized));
        assert_eq!(failed("other"), Some(Kind::Provider));
        let empty = run(
            Wire::Responses,
            &datas(&[r#"{"type":"response.completed","response":{"status":"completed"}}"#]),
        );
        assert_eq!(
            empty.error,
            Some(Refusal::new(Kind::Provider, "empty_response"))
        );
    }

    #[test]
    fn refusals_say_what_kind_they_are() {
        assert_eq!(
            classify(401, r#"{"detail":"Unauthorized"}"#).kind,
            Kind::Unauthorized
        );
        let limit = r#"{"error":{"type":"usage_limit_reached","message":"The usage limit has been reached"}}"#;
        assert_eq!(
            classify(429, limit),
            Refusal::new(Kind::Overloaded, "The usage limit has been reached")
        );
        assert_eq!(
            classify(500, r#"{"error":{"message":"boom"}}"#),
            Refusal::new(Kind::Overloaded, "boom")
        );
        assert_eq!(
            classify(400, "nope"),
            Refusal::new(Kind::Provider, "HTTP 400: nope")
        );
        let failed = r#"{"type":"response.failed","response":{"error":{"code":"context_length_exceeded","message":"too long"}}}"#;
        assert_eq!(
            run(Wire::Responses, &datas(&[failed])).error,
            Some(Refusal::new(Kind::TooLong, "too long"))
        );
    }
}
