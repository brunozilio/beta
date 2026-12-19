use builtin::ai_providers::wires::{chat, responses};
use sdk::{Kind, Refusal};

pub fn refused(status: u16, text: &str) -> Refusal {
    let found = responses::classify(status, text);
    if found.kind != Kind::Provider {
        return found;
    }
    let other = chat::classify(status, text);
    if other.kind == Kind::TooLong {
        other
    } else {
        found
    }
}
