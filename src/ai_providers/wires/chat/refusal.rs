use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::denied::denied;
use json::Value;

const SPENT: [&str; 2] = ["insufficient_quota", "billing_not_active"];
use sdk::{Kind, Refusal};

pub(super) fn failed_answer(error: &Value) -> String {
    match error.text("message") {
        "" => "the model failed without saying why".to_string(),
        message => message.to_string(),
    }
}

pub fn classify(status: u16, text: &str) -> Refusal {
    let parsed = parse(text).unwrap_or(Value::Null);
    let error = parsed.at("error");
    let reason = if error.is_object() {
        failed_answer(error)
    } else {
        text.to_string()
    };
    let spent = SPENT.contains(&error.text("code")) || SPENT.contains(&error.text("type"));
    if let Some(kind) = denied(status, &reason) {
        return Refusal::new(kind, reason);
    }
    if status == 413 || reason.contains("context length") || reason.contains("context_length") {
        return Refusal::new(Kind::TooLong, reason);
    }
    if spent {
        return Refusal::new(Kind::Provider, reason);
    }
    if status == 429 || status >= 500 {
        return Refusal::new(Kind::Overloaded, reason);
    }
    Refusal::new(Kind::Provider, reason)
}

#[cfg(test)]
mod tests;
