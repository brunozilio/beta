use crate::ai_providers::compatible::Compatible;
use sdk::Provider;
use std::sync::Arc;

pub fn registry() -> Vec<Arc<dyn Provider>> {
    vec![Arc::new(Compatible)]
}

#[cfg(test)]
mod tests;
