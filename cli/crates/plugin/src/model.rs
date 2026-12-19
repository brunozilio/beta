use crate::codec::{Fields, get};
use json::Value;

const LONGEST_NAME: usize = 32;
const LONGEST_ABOUT: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: String,
    pub about: String,
}

impl Model {
    pub fn new(name: &str, about: &str) -> Model {
        Model {
            name: name.to_string(),
            about: about.to_string(),
        }
    }
}

fn named(name: &str) -> bool {
    let mut chars = name.chars();
    let starts = chars.next().is_some_and(|first| first.is_ascii_lowercase());
    let rest = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    starts && rest && name.len() <= LONGEST_NAME
}

pub fn put(models: &[Model]) -> Value {
    let each = |model: &Model| {
        Fields::new()
            .with("name", &model.name)
            .with("about", &model.about)
            .done()
    };
    Value::Array(models.iter().map(each).collect())
}

fn one(entry: &Value) -> Result<Model, String> {
    let name: String = get(entry, "name")?;
    let about: String = get(entry, "about")?;
    if !named(&name) {
        return Err(format!(
            "models: {name} must start with a lowercase letter and hold only lowercase letters, digits and _, {LONGEST_NAME} at most"
        ));
    }
    if about.chars().count() > LONGEST_ABOUT {
        return Err(format!(
            "models: what {name} is for is longer than {LONGEST_ABOUT} characters"
        ));
    }
    Ok(Model { name, about })
}

pub fn taken(answer: &Value) -> Result<Vec<Model>, String> {
    let Some(found) = answer.get("models") else {
        return Ok(Vec::new());
    };
    let listed = found
        .as_array()
        .ok_or("models: expected a list of {name, about}")?;
    listed.iter().map(one).collect()
}

#[cfg(test)]
mod tests;
