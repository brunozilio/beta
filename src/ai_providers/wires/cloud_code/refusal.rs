use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::denied::forbidden;
use crate::obj;
use json::Value;
use sdk::{Kind, Refusal};

const SPENT: [&str; 2] = ["QUOTA_EXHAUSTED", "INSUFFICIENT_G1_CREDITS_BALANCE"];
const DAILY: [&str; 2] = ["PerDay", "Daily"];

fn daily(detail: &Value) -> bool {
    detail.list("violations").iter().any(|violation| {
        let quota = violation.text("quotaId");
        DAILY.iter().any(|word| quota.contains(word))
    })
}

fn spent(given: &Value) -> bool {
    given
        .list("details")
        .iter()
        .any(|detail| SPENT.contains(&detail.text("reason")) || daily(detail))
}

pub fn error(status: u16, given: &Value) -> Refusal {
    let message = given
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("the provider refused the turn");
    let kind = given.text("status");
    let code = if status == 0 {
        given.count("code")
    } else {
        u64::from(status)
    };
    let lower = message.to_lowercase();
    let too_long = [
        "token count",
        "too long",
        "exceeds the maximum number of tokens",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase));
    if too_long {
        return Refusal::new(Kind::TooLong, message);
    }
    if code == 401 || kind == "UNAUTHENTICATED" {
        return Refusal::new(Kind::Unauthorized, message);
    }
    if code == 403 || kind == "PERMISSION_DENIED" {
        return Refusal::new(forbidden(message), message);
    }
    if spent(given) {
        return Refusal::new(Kind::Provider, message);
    }
    let busy = ["RESOURCE_EXHAUSTED", "UNAVAILABLE", "INTERNAL"].contains(&kind);
    if code == 429 || (500..=599).contains(&code) || busy {
        return Refusal::new(Kind::Overloaded, message);
    }
    let shown = if code == 0 {
        message.to_string()
    } else {
        format!("HTTP {code}: {message}")
    };
    Refusal::new(Kind::Provider, shown)
}

pub fn classify(status: u16, text: &str) -> Refusal {
    let value = parse(text).unwrap_or(Value::Object(Vec::new()));
    let found = match &value {
        Value::Array(items)
            if items
                .first()
                .is_some_and(|first| first.at("error").is_object()) =>
        {
            items[0].at("error")
        }
        other => other.at("error"),
    };
    if found.is_object() {
        return error(status, found);
    }
    error(status, &obj! { "message" => text.trim() })
}

#[cfg(test)]
mod tests;
