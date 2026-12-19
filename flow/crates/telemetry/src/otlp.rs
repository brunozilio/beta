use json::Value;

pub(crate) const TEXT: usize = 4_096;
pub(crate) const MANY: usize = 128;
const NANOS: i64 = 1_000_000;
const LARGEST_INTEGER: f64 = 9_007_199_254_740_991.0;
const RELEASE: &str = env!("CARGO_PKG_VERSION");

pub(crate) fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

pub(crate) fn cut(value: &str, limit: usize) -> String {
    value.chars().take(limit).collect()
}

pub(crate) fn text(value: &str) -> Value {
    Value::String(cut(value, TEXT))
}

fn attribute(key: &str, value: Value) -> Value {
    object(vec![("key", text(key)), ("value", value)])
}

pub(crate) fn string(key: &str, value: &str) -> Value {
    attribute(key, object(vec![("stringValue", text(value))]))
}

pub(crate) fn integer(key: &str, value: i64) -> Value {
    attribute(key, object(vec![("intValue", text(&value.to_string()))]))
}

fn integral(number: f64) -> bool {
    number.fract() == 0.0 && number.abs() <= LARGEST_INTEGER
}

pub(crate) fn attributed(key: &str, value: &Value) -> Value {
    match value {
        Value::Bool(flag) => attribute(key, object(vec![("boolValue", Value::Bool(*flag))])),
        Value::Number(number) if integral(*number) => attribute(
            key,
            object(vec![("intValue", text(&format!("{number:.0}")))]),
        ),
        Value::Number(number) if number.is_finite() => {
            attribute(key, object(vec![("doubleValue", Value::Number(*number))]))
        }
        Value::String(said) => string(key, said),
        other => string(key, &other.to_json()),
    }
}

pub(crate) fn listed(given: &[(String, Value)]) -> (Vec<Value>, usize) {
    let kept = given
        .iter()
        .take(MANY)
        .map(|(key, value)| attributed(key, value))
        .collect();
    (kept, given.len().saturating_sub(MANY))
}

pub(crate) fn nanos(ms: i64) -> Value {
    text(&ms.saturating_mul(NANOS).max(0).to_string())
}

pub(crate) struct Envelope<'a> {
    pub resource: &'a [(String, String)],
    pub outer: &'a str,
    pub inner: &'a str,
    pub items: &'a str,
}

impl Envelope<'_> {
    pub(crate) fn wrap(&self, items: Vec<Value>) -> Value {
        let given = |wanted: &str| self.resource.iter().any(|(key, _)| key == wanted);
        let own = [
            ("service.name", sys::brand::name()),
            ("service.version", RELEASE),
        ];
        let defaults = own
            .into_iter()
            .filter(|(key, _)| !given(key))
            .map(|(key, value)| string(key, value));
        let chosen = self.resource.iter().map(|(key, value)| string(key, value));
        let resource = object(vec![(
            "attributes",
            Value::Array(defaults.chain(chosen).collect()),
        )]);
        let library = object(vec![
            ("name", text(sys::brand::name())),
            ("version", text(RELEASE)),
        ]);
        let scope = object(vec![("scope", library), (self.items, Value::Array(items))]);
        let wrapped = object(vec![
            ("resource", resource),
            (self.inner, Value::Array(vec![scope])),
        ]);
        object(vec![(self.outer, Value::Array(vec![wrapped]))])
    }
}

#[cfg(test)]
mod tests;
