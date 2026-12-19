use crate::jv::Jv;
use crate::wires::messages;
use sdk::{Kind, Refusal};

fn lost(message: &str) -> bool {
    let lower = message.to_lowercase();
    lower.contains("token")
        && ["revoked", "expired"]
            .iter()
            .any(|word| lower.contains(word))
}

pub fn refused(status: u16, text: &str) -> Refusal {
    let found = messages::classify(status, text);
    let error = crate::jv::parse(text).map(|value| value.at("error").clone());
    let denied = error.is_some_and(|error| error.text("type") == "permission_error");
    if !denied {
        return found;
    }
    let kind = if lost(&found.message) {
        Kind::Unauthorized
    } else {
        Kind::Provider
    };
    Refusal::new(kind, found.message)
}

#[cfg(test)]
mod tests;
