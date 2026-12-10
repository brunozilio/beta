mod decode;
mod encode;
mod output;
mod refusal;

pub use decode::{Fold, end, step};
pub use encode::body;
pub use refusal::classify;

use crate::ai_providers::jv::{Jv, Jx};
use json::Value;

pub const ORIGIN: &str = "OpenAi";

pub fn cache_key(body: &mut Value, key: Option<&str>) {
    if let Some(key) = key {
        body.set("prompt_cache_key", key.jx());
    }
}
