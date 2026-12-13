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
mod tests;
