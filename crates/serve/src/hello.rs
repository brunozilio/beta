use crate::machine::Machine;
use crate::refused::Nothing;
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
        let given = Value::Object(vec![(
            "telemetry".to_string(),
            params.get("telemetry").cloned().unwrap_or(Value::Null),
        )]);
        let telemetry = telemetry::settings(Some(&given), &Nothing)?;
        Ok(Hello {
            listens: listens.unwrap_or_default(),
            telemetry: telemetry.map(|kept| client(params, kept)).transpose()?,
        })
    }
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
