use json::Value;
use sdk::ports::Environment;
use telemetry::Telemetry;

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
    let headers = resolved(texts(entry, "headers")?, env)?;
    Telemetry::new(endpoint, headers, texts(entry, "attributes")?).map(Some)
}

#[cfg(test)]
mod tests;
