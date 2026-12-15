use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::denied::forbidden;
use json::Value;
use sdk::{Kind, Refusal};

const CAPPED: &str = "enforced_spend_limit_reached";

fn capped(error: &Value) -> bool {
    error.at("details").text("error_code") == CAPPED
}

pub fn stream_error(error: &Value) -> Refusal {
    let message = error.text("message");
    let kind = error.text("type");
    if kind == "invalid_request_error" && message.contains("prompt is too long") {
        return Refusal::new(Kind::TooLong, message);
    }
    let kind = match kind {
        "authentication_error" => Kind::Unauthorized,
        "permission_error" => forbidden(message),
        "request_too_large" => Kind::TooLong,
        "rate_limit_error" if capped(error) => Kind::Provider,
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
        401 => Refusal::new(Kind::Unauthorized, text),
        403 => Refusal::new(forbidden(text), text),
        413 => Refusal::new(Kind::TooLong, text),
        429 | 500..=u16::MAX => Refusal::new(Kind::Overloaded, format!("HTTP {status}")),
        _ => Refusal::new(Kind::Provider, format!("HTTP {status}: {text}")),
    }
}

#[cfg(test)]
mod tests;
