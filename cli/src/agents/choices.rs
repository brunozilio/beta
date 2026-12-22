use json::Value;
use sdk::{Choosing, Models, Offered, Pick};

pub const SMALL_MODEL: &str = "small_model";
pub const SMALL_EFFORT: &str = "small_effort";
pub const EXECUTE_MODEL: &str = "execute_model";
pub const EXECUTE_EFFORT: &str = "execute_effort";
pub const KEYS: [&str; 4] = [SMALL_MODEL, SMALL_EFFORT, EXECUTE_MODEL, EXECUTE_EFFORT];
pub const DEFAULT_SMALL_EFFORT: &str = "low";
pub const SMALL: &str = "small";
pub const PLAN: &str = "plan";
pub const BUILT_IN: [&str; 9] = [
    SMALL, "explore", "haiku", "execute", "sonnet", PLAN, "main", "opus", "fable",
];
const ROLE_KEY: &str = "_model";
const ROLE_EFFORT: &str = "_effort";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tiered {
    pub provider: String,
    pub tier: String,
    pub model: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Role {
    pub plugin: String,
    pub name: String,
}

impl Role {
    pub fn key(&self) -> String {
        key(&self.name)
    }

    pub fn effort_key(&self) -> String {
        effort_key(&self.name)
    }
}

pub fn key(role: &str) -> String {
    format!("{role}{ROLE_KEY}")
}

pub fn effort_key(role: &str) -> String {
    format!("{role}{ROLE_EFFORT}")
}

pub fn role_key(key: &str) -> bool {
    let name = key.strip_suffix(ROLE_KEY);
    let Some(name) = name.or_else(|| key.strip_suffix(ROLE_EFFORT)) else {
        return false;
    };
    let mut chars = name.chars();
    let starts = chars.next().is_some_and(|first| first.is_ascii_lowercase());
    starts && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

#[derive(Default)]
pub struct Choices {
    tiers: Vec<Tiered>,
    roles: Vec<String>,
}

impl Choices {
    pub fn new(tiers: Vec<Tiered>) -> Choices {
        Choices {
            tiers,
            roles: Vec::new(),
        }
    }

    pub fn with_roles(self, roles: &[Role]) -> Choices {
        Choices {
            roles: roles.iter().map(|role| role.name.clone()).collect(),
            ..self
        }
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
    let wanted = choosing.config.get(setting).and_then(Value::as_str)?;
    let (provider, bare) = wanted.split_once(':')?;
    (!provider.is_empty() && !bare.is_empty()).then(|| wanted.to_string())
}

fn thinking(choosing: &Choosing, key: &str) -> Option<String> {
    let level = setting(choosing.config.get(key));
    (!level.is_empty()).then(|| level.to_string())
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

impl Choices {
    fn role(&self, name: &str, choosing: &Choosing) -> Option<Pick> {
        let role = self.roles.iter().find(|role| *role == name)?;
        let model = chosen(choosing, &key(role)).or_else(|| routed(&self.tiers, choosing, role));
        Some(Pick {
            model,
            effort: thinking(choosing, &effort_key(role)),
        })
    }
}

impl Models for Choices {
    fn pick(&self, name: &str, choosing: &Choosing) -> Option<Pick> {
        let (tier, setting) = match name {
            SMALL | "explore" | "haiku" => (name, SMALL_MODEL),
            "execute" | "sonnet" => ("execute", EXECUTE_MODEL),
            PLAN | "main" | "opus" | "fable" => (name, ""),
            _ => return self.role(name, choosing),
        };
        let tier = if name == "haiku" { SMALL } else { tier };
        let model = chosen(choosing, setting).or_else(|| routed(&self.tiers, choosing, tier));
        let effort = match setting {
            SMALL_MODEL => Some(small_effort(choosing.config.get(SMALL_EFFORT)).to_string()),
            EXECUTE_MODEL => thinking(choosing, EXECUTE_EFFORT),
            _ => None,
        };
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
