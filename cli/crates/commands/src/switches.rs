use harness::Session;
use json::Value;

pub const INSIGHTS: &str = "insights";
pub const SUGGEST: &str = "suggest";
pub const METER: &str = "meter";
pub const CODE_MODE: &str = "code_mode";
pub const CONNECTORS: &str = "connectors";

pub fn on(session: &Session, key: &str) -> bool {
    let default = matches!(key, METER | CODE_MODE);
    match session.section(key) {
        Some(Value::Bool(on)) => *on,
        _ => default,
    }
}

pub fn set(session: &mut Session, key: &str, on: bool) -> Result<(), String> {
    session.set_section(key, Some(Value::Bool(on)))
}

pub fn connectors(session: &Session) -> Vec<Value> {
    let listed = session.section(CONNECTORS).and_then(Value::as_array);
    listed.unwrap_or_default().to_vec()
}

pub fn set_connectors(session: &mut Session, connectors: Vec<Value>) -> Result<(), String> {
    session.set_section(CONNECTORS, Some(Value::Array(connectors)))
}
