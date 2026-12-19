use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::denied::forbidden;
use json::Value;
use sdk::{Kind, Refusal};

const SPENT: [&str; 3] = [
    "MONTHLY_REQUEST_COUNT",
    "DAILY_REQUEST_COUNT",
    "OVERAGE_REQUEST_LIMIT_EXCEEDED",
];

fn is_spent(given: &Value) -> bool {
    SPENT.contains(&given.text("reason"))
}

pub fn error(kind: &str, given: &Value) -> Refusal {
    let message = [given.text("message"), given.text("Message")]
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or(kind);
    let named = kind.rsplit('#').next().unwrap_or(kind);
    if given.text("reason") == "CONTENT_LENGTH_EXCEEDS_THRESHOLD" || message.contains("too long") {
        return Refusal::new(Kind::TooLong, message);
    }
    if is_spent(given) {
        return Refusal::new(Kind::Provider, message);
    }
    let found = match named {
        "UnauthorizedException" | "ExpiredTokenException" => Kind::Unauthorized,
        "AccessDeniedException" => forbidden(message),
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
    let said = if found.message.is_empty() {
        text
    } else {
        &found.message
    };
    match status {
        401 => Refusal::new(Kind::Unauthorized, text),
        403 if forbidden(said) == Kind::Unauthorized => Refusal::new(Kind::Unauthorized, text),
        429 | 500..=u16::MAX if !is_spent(&parsed) => Refusal::new(Kind::Overloaded, found.message),
        _ => Refusal::new(Kind::Provider, format!("HTTP {status}: {said}")),
    }
}

#[cfg(test)]
mod tests;
