use crate::otlp::{attribute, library, nanos, object, resource, text};
use json::Value;

const TRACE: usize = 32;
const SPAN: usize = 16;
const WHOLE: f64 = 9e15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warn,
    Error,
}

impl Severity {
    fn number(self) -> f64 {
        match self {
            Severity::Info => 9.0,
            Severity::Warn => 13.0,
            Severity::Error => 17.0,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Severity::Info => "INFO",
            Severity::Warn => "WARN",
            Severity::Error => "ERROR",
        }
    }
}

pub struct Log<'a> {
    pub at_ms: i64,
    pub severity: Severity,
    pub event: &'a str,
    pub body: Value,
    pub attributes: Vec<(&'a str, Value)>,
    pub trace: &'a str,
    pub span: &'a str,
}

pub fn line(log: &Log, attributes: &[(String, String)]) -> Value {
    let scope = object(vec![
        ("scope", library()),
        ("logRecords", Value::Array(vec![record(log)])),
    ]);
    let resource_logs = object(vec![
        ("resource", resource(attributes)),
        ("scopeLogs", Value::Array(vec![scope])),
    ]);
    object(vec![("resourceLogs", Value::Array(vec![resource_logs]))])
}

fn record(log: &Log) -> Value {
    let at = nanos(log.at_ms);
    let mut fields = vec![
        ("timeUnixNano", at.clone()),
        ("observedTimeUnixNano", at),
        ("severityNumber", Value::Number(log.severity.number())),
        ("severityText", text(log.severity.text())),
    ];
    if !log.event.is_empty() {
        fields.push(("eventName", text(log.event)));
    }
    fields.push(("body", any(&log.body)));
    let attributes = log.attributes.iter();
    let attributes = attributes.map(|(key, value)| attribute(key, any(value)));
    fields.push(("attributes", Value::Array(attributes.collect())));
    if id(log.trace, TRACE) {
        fields.push(("traceId", text(log.trace)));
        if id(log.span, SPAN) {
            fields.push(("spanId", text(log.span)));
        }
    }
    object(fields)
}

fn id(given: &str, length: usize) -> bool {
    let hex = given.bytes().all(|byte| byte.is_ascii_hexdigit());
    given.len() == length && hex && given.bytes().any(|byte| byte != b'0')
}

fn listed(kind: &str, values: Vec<Value>) -> Value {
    object(vec![(kind, object(vec![("values", Value::Array(values))]))])
}

pub fn any(value: &Value) -> Value {
    match value {
        Value::Null => object(Vec::new()),
        Value::Bool(flag) => object(vec![("boolValue", Value::Bool(*flag))]),
        Value::Number(number) if number.fract() == 0.0 && number.abs() < WHOLE => {
            object(vec![("intValue", text(&(*number as i64).to_string()))])
        }
        Value::Number(number) => object(vec![("doubleValue", Value::Number(*number))]),
        Value::String(said) => object(vec![("stringValue", text(said))]),
        Value::Array(items) => listed("arrayValue", items.iter().map(any).collect()),
        Value::Object(fields) => {
            let pairs = fields.iter().map(|(key, value)| attribute(key, any(value)));
            listed("kvlistValue", pairs.collect())
        }
    }
}

fn within<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).unwrap_or_default()
}

fn values(list: &Value) -> &[Value] {
    within(list, "values")
}

fn whole(inner: &Value) -> Value {
    let parsed = inner.as_str().and_then(|said| said.parse::<i64>().ok());
    parsed.map_or_else(|| inner.clone(), |number| Value::Number(number as f64))
}

pub fn plain(any: &Value) -> Value {
    let Some([(kind, inner)]) = any.as_object() else {
        return Value::Null;
    };
    match kind.as_str() {
        "stringValue" | "boolValue" | "doubleValue" => inner.clone(),
        "intValue" => whole(inner),
        "arrayValue" => Value::Array(values(inner).iter().map(plain).collect()),
        "kvlistValue" => pairs(values(inner)),
        _ => Value::Null,
    }
}

pub fn pairs(list: &[Value]) -> Value {
    let pair = |pair: &Value| {
        let key = pair.get("key")?.as_str()?.to_string();
        Some((key, plain(pair.get("value")?)))
    };
    Value::Object(list.iter().filter_map(pair).collect())
}

pub fn records(line: &Value) -> Vec<&Value> {
    let resources = within(line, "resourceLogs").iter();
    let scopes = resources.flat_map(|resource| within(resource, "scopeLogs"));
    scopes
        .flat_map(|scope| within(scope, "logRecords"))
        .collect()
}

#[cfg(test)]
mod tests;
