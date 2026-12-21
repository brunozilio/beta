use crate::voice::Place;
use harness::Session;
use json::Value;

pub const SECTION: &str = "mind";
const RUNS: &str = "runs";

pub fn runs(section: Option<&Value>) -> Place {
    let key = section.and_then(|value| value.get(RUNS));
    Place::from_key(key.and_then(Value::as_str).unwrap_or_default())
}

pub fn keep(session: &mut Session, place: Place) -> Result<(), String> {
    let runs = Value::String(place.key().to_string());
    let value = Value::Object(vec![(RUNS.to_string(), runs)]);
    session.set_section(SECTION, Some(value))
}

#[cfg(test)]
mod tests;
