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
mod tests;
