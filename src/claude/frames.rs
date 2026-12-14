use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::wires::messages;
use sdk::{Kind, Refusal};

pub fn refused(status: u16, text: &str) -> Refusal {
    let found = messages::classify(status, text);
    let side = builtin::ai_providers::jv::parse(text)
        .is_some_and(|value| value.at("error").text("type") == "permission_error");
    if side {
        Refusal::new(Kind::Provider, found.message)
    } else {
        found
    }
}

#[cfg(test)]
mod tests;
