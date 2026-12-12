use json::Value;
use sdk::ports::Environment;

const LOCAL: [&str; 2] = ["http://localhost", "http://127.0.0.1"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Telemetry {
    pub endpoint: String,
    pub headers: Vec<(String, String)>,
    pub attributes: Vec<(String, String)>,
    pub content: bool,
}

fn texts(entry: &Value, key: &str) -> Result<Vec<(String, String)>, String> {
    let Some(found) = entry.get(key) else {
        return Ok(Vec::new());
    };
    let fields = found.as_object().ok_or_else(|| {
        format!("telemetry.{key} in the settings must be an object of texts; fix it")
    })?;
    let text = |(name, value): &(String, Value)| match value.as_str() {
        Some(text) => Ok((name.clone(), text.to_string())),
        None => Err(format!(
            "telemetry.{key}.{name} in the settings must be a text; fix it"
        )),
    };
    fields.iter().map(text).collect()
}

fn content(entry: &Value) -> Result<bool, String> {
    match entry.get("content") {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(on)) => Ok(*on),
        Some(_) => {
            Err("telemetry.content in the settings must be true or false; fix it".to_string())
        }
    }
}

fn resolved(
    headers: Vec<(String, String)>,
    env: &dyn Environment,
) -> Result<Vec<(String, String)>, String> {
    let resolve = |(name, given): (String, String)| match given.strip_prefix('$') {
        None => Ok((name, given)),
        Some(wanted) => env.var(wanted).map(|found| (name, found)).ok_or_else(|| {
            format!("the {wanted} variable for telemetry is not set; set it and start again")
        }),
    };
    headers.into_iter().map(resolve).collect()
}

pub fn settings(
    config: Option<&Value>,
    env: &dyn Environment,
) -> Result<Option<Telemetry>, String> {
    let Some(entry) = config.and_then(|config| config.get("telemetry")) else {
        return Ok(None);
    };
    if *entry == Value::Null {
        return Ok(None);
    }
    let endpoint = entry.get("endpoint").and_then(Value::as_str).unwrap_or("");
    let safe =
        endpoint.starts_with("https://") || LOCAL.iter().any(|local| endpoint.starts_with(local));
    if !safe {
        return Err(format!(
            "telemetry.endpoint is `{endpoint}`; use https:// or a local address such as http://localhost:4318"
        ));
    }
    Ok(Some(Telemetry {
        endpoint: endpoint.trim_end_matches('/').to_string(),
        headers: resolved(texts(entry, "headers")?, env)?,
        attributes: texts(entry, "attributes")?,
        content: content(entry)?,
    }))
}

#[cfg(test)]
mod tests;
