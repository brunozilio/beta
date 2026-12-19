use std::sync::OnceLock;

use json::Value;
use json::schema::Schema;

pub fn tools() -> &'static [Value] {
    static TOOLS: OnceLock<Vec<Value>> = OnceLock::new();
    TOOLS.get_or_init(|| {
        let text = DECLARED.replace("{{NAME}}", &toolbox::brand::title());
        json::parse(&text)
            .ok()
            .and_then(|value| value.as_array().map(<[Value]>::to_vec))
            .unwrap_or_default()
    })
}

pub fn known(name: &str) -> bool {
    tools()
        .iter()
        .any(|tool| crate::value::text(tool, "name") == name)
}

pub fn schema(tool: &Value) -> Schema {
    let declared = tool.get("inputSchema").cloned().unwrap_or(Value::Null);
    Schema::Declared(Box::new(declared))
}

const DECLARED: &str = include_str!("../spec/tools.json");

#[cfg(test)]
mod tests;
