use crate::Telemetry;

pub fn client_attribute(field: &str) -> String {
    format!("{}.client.{field}", sys::brand::name())
}

pub fn client(mut kept: Telemetry, name: Option<String>, version: Option<String>) -> Telemetry {
    for (field, given) in [("name", name), ("version", version)] {
        let key = client_attribute(field);
        if !kept.attributes.iter().any(|(set, _)| *set == key) {
            kept.attributes.extend(given.map(|value| (key, value)));
        }
    }
    kept
}

#[cfg(test)]
mod tests;
