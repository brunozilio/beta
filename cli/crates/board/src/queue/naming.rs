use super::QUEUED;
use crate::card::Card;
use crate::value::{list, text};
use json::Value;

pub fn has(card: &Card, id: &str) -> bool {
    let mut all = card.items().iter().chain(list(&card.0, QUEUED));
    !id.is_empty() && all.any(|each| text(each, "id") == id)
}

pub fn named(body: &Value) -> Result<&str, String> {
    let id = text(body, "id");
    let plain = |each: u8| each.is_ascii_alphanumeric() || each == b'-';
    match id.len() <= 64 && id.bytes().all(plain) {
        true => Ok(id),
        false => Err("name the message with letters, digits and hyphens".to_string()),
    }
}
