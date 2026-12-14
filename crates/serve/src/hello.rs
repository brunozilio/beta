use crate::machine::Machine;
use json::Value;
use telemetry::Telemetry;
use wire::codec::{Fields, get};

pub const PROTOCOL: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Hello {
    pub(crate) listens: Vec<String>,
    pub(crate) telemetry: Option<Telemetry>,
}

impl Hello {
    pub(crate) fn take(params: &Value) -> Result<Hello, String> {
        let protocol: u64 = get(params, "protocol")?;
        if protocol != PROTOCOL {
            return Err(format!(
                "the channel speaks protocol {protocol} and this engine speaks {PROTOCOL}; use the SDK made for this engine"
            ));
        }
        let listens: Option<Vec<String>> = get(params, "listens")?;
        let telemetry = params
            .get("telemetry")
            .filter(|given| **given != Value::Null)
            .map(telemetry_of)
            .transpose()?;
        Ok(Hello {
            listens: listens.unwrap_or_default(),
            telemetry: telemetry.map(|kept| client(params, kept)).transpose()?,
        })
    }
}

fn telemetry_of(given: &Value) -> Result<Telemetry, String> {
    let endpoint = given.get("endpoint").and_then(Value::as_str).unwrap_or("");
    Telemetry::new(
        endpoint,
        texts(given, "headers")?,
        texts(given, "attributes")?,
    )
}

fn texts(given: &Value, key: &str) -> Result<Vec<(String, String)>, String> {
    let Some(found) = given.get(key).filter(|found| **found != Value::Null) else {
        return Ok(Vec::new());
    };
    let fields = found
        .as_object()
        .ok_or_else(|| format!("telemetry.{key} must be an object of texts; fix the hello"))?;
    let text = |(name, value): &(String, Value)| match value.as_str() {
        Some(text) => Ok((name.clone(), text.to_string())),
        None => Err(format!(
            "telemetry.{key}.{name} must be a text; fix the hello"
        )),
    };
    fields.iter().map(text).collect()
}

fn client(params: &Value, kept: Telemetry) -> Result<Telemetry, String> {
    let Some(client) = params.get("client").filter(|given| **given != Value::Null) else {
        return Ok(kept);
    };
    let name: Option<String> = get(client, "name").map_err(|error| format!("client: {error}"))?;
    let version: Option<String> =
        get(client, "version").map_err(|error| format!("client: {error}"))?;
    Ok(telemetry::client(kept, name, version))
}

pub(crate) fn welcome(machine: &Machine) -> Value {
    let engine = Fields::new()
        .with("name", &machine.engine.name)
        .with("version", &machine.engine.version)
        .with("build", &machine.engine.build);
    Fields::new()
        .with("protocol", &PROTOCOL)
        .value("engine", engine.done())
        .with("home", &machine.home)
        .value("problems", Value::Array(Vec::new()))
        .done()
}

#[cfg(test)]
mod tests;
