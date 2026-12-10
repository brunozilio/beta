mod decode;
mod encode;
mod refusal;

pub use decode::{Fold, end, step};
pub use encode::{body, cache_marks};
pub use refusal::classify;

pub const ORIGIN: &str = "Anthropic";
