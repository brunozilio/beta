use json::Value;
use sdk::{Choosing, Models, Offered, Pick};

pub const SMALL_MODEL: &str = "small_model";
pub const SMALL_EFFORT: &str = "small_effort";
pub const EXECUTE_MODEL: &str = "execute_model";
pub const REVIEW_MODEL: &str = "review_model";
pub const KEYS: [&str; 4] = [SMALL_MODEL, SMALL_EFFORT, EXECUTE_MODEL, REVIEW_MODEL];
pub const DEFAULT_SMALL_EFFORT: &str = "low";
pub const SMALL: &str = "small";
pub const PLAN: &str = "plan";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tiered {
    pub provider: String,
    pub tier: String,
    pub model: String,
}

#[derive(Default)]
pub struct Choices {
    tiers: Vec<Tiered>,
}

impl Choices {
    pub fn new(tiers: Vec<Tiered>) -> Choices {
        Choices { tiers }
    }
}

pub fn small_effort(config: Option<&Value>) -> &str {
    match config.and_then(Value::as_str).unwrap_or_default() {
        "" => DEFAULT_SMALL_EFFORT,
        chosen => chosen,
    }
}

pub fn setting(config: Option<&Value>) -> &str {
    config.and_then(Value::as_str).unwrap_or_default()
}

pub fn checked(model: &str, providers: &[&str]) -> Result<(), String> {
    if model.is_empty() {
        return Ok(());
    }
    let Some((provider, _)) = model.split_once(':') else {
        return Err(format!(
            "`{model}` is not a model id; they look like provider:model"
        ));
    };
    match providers.contains(&provider) {
        true => Ok(()),
        false => Err(format!(
            "there is no provider named {provider}; use one of: {}",
            providers.join(", ")
        )),
    }
}

fn chosen(choosing: &Choosing, setting: &str) -> Option<String> {
    let provider = choosing.provider.info().id;
    let wanted = choosing.config.get(setting).and_then(Value::as_str)?;
    let bare = wanted.strip_prefix(provider)?.strip_prefix(':')?;
    (!bare.is_empty()).then(|| wanted.to_string())
}

fn routed(tiers: &[Tiered], choosing: &Choosing, tier: &str) -> Option<String> {
    let provider = choosing.provider.info().id;
    let wanted = tiers
        .iter()
        .find(|each| each.provider == provider && each.tier == tier)?;
    let listed = choosing.models.iter();
    let mut listed = listed.filter(|model| model.provider == provider);
    let found = listed.find(|model| model.bare_id() == wanted.model)?;
    Some(found.id.clone())
}

const MODELS: [&str; 4] = ["sonnet", "opus", "haiku", "fable"];

impl Models for Choices {
    fn pick(&self, name: &str, choosing: &Choosing) -> Option<Pick> {
        let (tier, setting, small) = match name {
            SMALL | "explore" | "haiku" => (name, SMALL_MODEL, true),
            "execute" | "sonnet" => ("execute", EXECUTE_MODEL, false),
            "review" => (name, REVIEW_MODEL, false),
            PLAN | "main" | "opus" | "fable" => (name, "", false),
            _ => return None,
        };
        let tier = if name == "haiku" { SMALL } else { tier };
        let model = chosen(choosing, setting).or_else(|| routed(&self.tiers, choosing, tier));
        let effort = small.then(|| small_effort(choosing.config.get(SMALL_EFFORT)).to_string());
        Some(Pick { model, effort })
    }

    fn offered(&self) -> Option<Offered> {
        Some(Offered {
            names: &MODELS,
            about: "Optional model for this agent: haiku for the small model, sonnet for the execute model, opus or fable for the main one",
        })
    }
}

#[cfg(test)]
mod tests;
