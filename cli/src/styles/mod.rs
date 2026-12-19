mod concise;
mod explanatory;
mod learning;
mod proactive;

use json::Value;

pub const KEY: &str = "style";
pub const DEFAULT: &str = "default";

pub trait Style: Send + Sync {
    fn name(&self) -> &'static str;

    fn description(&self) -> &'static str;

    fn instructions(&self) -> &'static str;

    fn reminder(&self) -> &'static str {
        ""
    }
}

pub fn all() -> Vec<Box<dyn Style>> {
    vec![
        Box::new(concise::Concise),
        Box::new(proactive::Proactive),
        Box::new(explanatory::Explanatory),
        Box::new(learning::Learning),
    ]
}

pub fn found(name: &str) -> Option<Box<dyn Style>> {
    all().into_iter().find(|style| style.name() == name)
}

pub fn chosen(section: Option<&Value>) -> String {
    let named = section.and_then(Value::as_str).unwrap_or_default();
    found(named).map_or(DEFAULT.to_string(), |style| style.name().to_string())
}

pub fn checked(name: &str) -> Result<Option<Value>, String> {
    if name == DEFAULT {
        return Ok(None);
    }
    if found(name).is_none() {
        let mut known = vec![DEFAULT.to_string()];
        known.extend(all().iter().map(|style| style.name().to_string()));
        return Err(format!(
            "there is no style named {name}; use one of: {}",
            known.join(", ")
        ));
    }
    Ok(Some(Value::String(name.to_string())))
}

#[cfg(test)]
mod tests;
