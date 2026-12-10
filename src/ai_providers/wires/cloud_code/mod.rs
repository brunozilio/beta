mod decode;
mod encode;
mod refusal;
mod search;

pub use decode::{Fold, end, step};
pub use encode::body;
pub use refusal::classify;

use crate::ai_providers::jv::Jv;
use json::Value;

pub const ORIGIN: &str = "cloud_code";
pub const SKIP_SIGNATURE: &str = "skip_thought_signature_validator";

pub fn level(effort: &str) -> &str {
    if effort == "low" || effort == "medium" {
        effort
    } else {
        "high"
    }
}

pub fn is_server_tool(part: &Value) -> bool {
    part.at("toolCall").is_object() || part.at("toolResponse").is_object()
}

#[cfg(test)]
mod tests {
    use super::level;

    #[test]
    fn the_effort_is_the_thinking_level_the_protocol_names() {
        let levels: Vec<&str> = ["low", "medium", "high", "xhigh", "max"]
            .into_iter()
            .map(level)
            .collect();
        assert_eq!(levels, vec!["low", "medium", "high", "high", "high"]);
    }
}
