use super::ID;
use super::described::described;
use super::encode::adaptive;
use crate::support::{EFFORTS, items, reasoning};
use crate::wires::catalog::{DEFAULT_FIELDS, model};
use json::Value;
use sdk::{Capabilities, Ctx, Model, Page};

fn dialed(name: &str) -> bool {
    adaptive(name) || name.starts_with("claude-opus-4-5")
}

pub fn page(value: &Value) -> Result<Page, String> {
    let models = items(value, "data")?
        .iter()
        .filter_map(|item| model(ID, item, &DEFAULT_FIELDS))
        .map(|mut found| {
            reasoning(&mut found, true);
            described(found)
        })
        .collect();
    Ok(Page { models, next: None })
}

pub fn finish(ctx: &Ctx, models: Vec<Model>) -> Vec<Model> {
    if !models.is_empty() {
        return models;
    }
    ctx.settings
        .words("fallback_models")
        .iter()
        .map(|id| {
            let mut fallback = Model::new(ID, id, id);
            if dialed(id) {
                let levels = EFFORTS.iter().map(|level| (*level).to_string()).collect();
                fallback.capabilities = Some(Capabilities {
                    reasoning_levels: levels,
                    ..Capabilities::default()
                });
            }
            described(fallback)
        })
        .collect()
}

#[cfg(test)]
mod tests;
