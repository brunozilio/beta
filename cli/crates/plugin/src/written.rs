use json::Value;

const LARGEST: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub name: String,
    pub document: String,
}

impl Written {
    pub fn new(name: &str, document: &str) -> Written {
        Written {
            name: name.to_string(),
            document: document.to_string(),
        }
    }
}

pub fn all(listed: &[(&str, &str)], filled: impl Fn(&str) -> String) -> Vec<Written> {
    let each = |(name, document): &(&str, &str)| Written::new(name, &filled(document));
    listed.iter().map(each).collect()
}

#[macro_export]
macro_rules! skills {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../skills/", $name, "/SKILL.md")))),*]
    };
}

#[macro_export]
macro_rules! agents {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../agents/", $name, ".md")))),*]
    };
}

pub fn put(listed: &[Written]) -> Value {
    let each = |written: &Written| {
        Value::Object(vec![
            ("name".to_string(), Value::String(written.name.clone())),
            (
                "document".to_string(),
                Value::String(written.document.clone()),
            ),
        ])
    };
    Value::Array(listed.iter().map(each).collect())
}

pub fn taken(answer: &Value, key: &str) -> Result<Vec<Written>, String> {
    let Some(found) = answer.get(key) else {
        return Ok(Vec::new());
    };
    let listed = found
        .as_array()
        .ok_or_else(|| format!("{key}: expected a list of {{name, document}}"))?;
    listed.iter().map(|each| one(each, key)).collect()
}

fn one(entry: &Value, key: &str) -> Result<Written, String> {
    let text = |field: &str| entry.get(field).and_then(Value::as_str);
    let (Some(name), Some(document)) = (text("name"), text("document")) else {
        return Err(format!(
            "{key}: every entry needs a `name` and a `document` text"
        ));
    };
    if document.len() > LARGEST {
        return Err(format!(
            "{key}: {name} is larger than {} KB",
            LARGEST / 1024
        ));
    }
    Ok(Written::new(name, document))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    pub name: String,
    pub document: String,
    pub flow: String,
}

pub fn put_flows(listed: &[Flow]) -> Value {
    let text = |value: &str| Value::String(value.to_string());
    let each = |flow: &Flow| {
        Value::Object(vec![
            ("name".to_string(), text(&flow.name)),
            ("document".to_string(), text(&flow.document)),
            ("flow".to_string(), text(&flow.flow)),
        ])
    };
    Value::Array(listed.iter().map(each).collect())
}

pub fn flows(answer: &Value) -> Result<Vec<Flow>, String> {
    let Some(found) = answer.get("workflows") else {
        return Ok(Vec::new());
    };
    let listed = found
        .as_array()
        .ok_or("workflows: expected a list of {name, document, flow}")?;
    listed.iter().map(flowed).collect()
}

fn flowed(entry: &Value) -> Result<Flow, String> {
    let written = one(entry, "workflows")?;
    let Some(flow) = entry.get("flow").and_then(Value::as_str) else {
        return Err(format!(
            "workflows: {} needs a `flow` text, its flow.json",
            written.name
        ));
    };
    if flow.len() > LARGEST {
        return Err(format!(
            "workflows: the flow of {} is larger than {} KB",
            written.name,
            LARGEST / 1024
        ));
    }
    Ok(Flow {
        name: written.name,
        document: written.document,
        flow: flow.to_string(),
    })
}

#[cfg(test)]
mod tests;
