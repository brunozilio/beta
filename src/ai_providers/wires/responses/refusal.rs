use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::denied::{forbidden, spent};
use crate::ai_providers::wires::{Step, fail};
use json::Value;
use sdk::{Kind, Refusal};

const SPENT: [&str; 4] = [
    "usage_limit_reached",
    "usage_not_included",
    "insufficient_quota",
    "billing_not_active",
];

fn code(error: &Value) -> &str {
    error
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or_else(|| error.text("type"))
}

fn is_spent(error: &Value) -> bool {
    SPENT.contains(&code(error))
}

pub fn failure(error: &Value) -> Refusal {
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("the response failed");
    if is_spent(error) {
        return Refusal::new(Kind::Provider, spent(message, error));
    }
    let kind = match code(error) {
        "rate_limit_exceeded" | "server_error" | "server_is_overloaded" => Kind::Overloaded,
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

fn forbidden_answer(said: Option<&Value>, text: &str) -> Refusal {
    let Some(error) = said else {
        return Refusal::new(forbidden(text), text);
    };
    let found = failure(error);
    if found.kind == Kind::Provider && !is_spent(error) {
        Refusal::new(forbidden(&found.message), found.message)
    } else {
        found
    }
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
    let said = error.filter(|error| error.get("message").is_some_and(|m| m.as_str().is_some()));
    if status == 401 {
        return Refusal::new(Kind::Unauthorized, text);
    }
    if status == 403 {
        return forbidden_answer(said, text);
    }
    let overloaded = status == 429 || status >= 500;
    if let Some(error) = said {
        let found = failure(error);
        return if found.kind == Kind::Provider && overloaded && !is_spent(error) {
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
