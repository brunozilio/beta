use super::canonical::canonical;
use crate::chat::python::{self, Style};
use json::Value;

pub const STRING: u8 = 1;
const INTEGER: u8 = 2;
const NUMBER: u8 = 4;
const BOOLEAN: u8 = 8;
const NULL: u8 = 16;
const OBJECT: u8 = 32;
const ARRAY: u8 = 64;
const DEEPEST: usize = 64;

pub type Types = Option<u8>;

fn named(name: &str) -> Types {
    match name {
        "string" => Some(STRING),
        "integer" => Some(INTEGER),
        "number" => Some(NUMBER),
        "boolean" => Some(BOOLEAN),
        "null" => Some(NULL),
        "object" => Some(OBJECT),
        "array" => Some(ARRAY),
        _ => None,
    }
}

fn kind(value: &Value, float: bool) -> u8 {
    match value {
        Value::Null => NULL,
        Value::Bool(_) => BOOLEAN,
        Value::Number(number) if !float && number.fract() == 0.0 => INTEGER,
        Value::Number(_) => NUMBER,
        Value::String(_) => STRING,
        Value::Array(_) => ARRAY,
        Value::Object(_) => OBJECT,
    }
}

fn narrowed(types: Types, other: Types) -> Types {
    let (Some(one), Some(two)) = (types, other) else {
        return types.or(other);
    };
    let crossed = |a: u8, b: u8| a & NUMBER != 0 && b & INTEGER != 0;
    let widened = if crossed(one, two) || crossed(two, one) {
        INTEGER
    } else {
        0
    };
    Some(one & two | widened)
}

fn own(schema: &Value, depth: usize) -> Types {
    match schema.get("type") {
        Some(Value::String(name)) => return named(name),
        Some(Value::Array(names)) => {
            return names
                .iter()
                .try_fold(0, |all, name| Some(all | named(name.as_str()?)?));
        }
        _ => {}
    }
    let values = match (schema.get("const"), schema.get("enum")) {
        (Some(value), _) => Some(std::slice::from_ref(value)),
        (None, Some(Value::Array(values))) => Some(values.as_slice()),
        _ => None,
    };
    if let Some(values) = values {
        return Some(values.iter().fold(0, |all, value| all | kind(value, false)));
    }
    let members = schema.get("anyOf").or_else(|| schema.get("oneOf"));
    let members = members.and_then(Value::as_array).unwrap_or_default();
    let found = members.iter().filter_map(|member| types(member, depth + 1));
    found.reduce(|one, two| one | two)
}

pub fn types(schema: &Value, depth: usize) -> Types {
    if depth > DEEPEST || schema.as_object().is_none() {
        return (*schema == Value::Bool(false)).then_some(0);
    }
    let narrowing = schema
        .get("allOf")
        .and_then(Value::as_array)
        .unwrap_or_default();
    let narrow = |result, member| narrowed(result, types(member, depth + 1));
    narrowing.iter().fold(own(schema, depth), narrow)
}

fn literal(text: &str) -> Option<Value> {
    match python::strip(text) {
        "True" => Some(Value::Bool(true)),
        "False" => Some(Value::Bool(false)),
        "None" => Some(Value::Null),
        _ => None,
    }
}

pub fn converted(text: &str, types: u8) -> String {
    let Ok(value) = json::parse(text) else {
        return match literal(text) {
            Some(value) if types & STRING == 0 && types & kind(&value, false) != 0 => {
                python::dumps(&value, Style::Compact)
            }
            _ => python::quoted(text, Style::Compact),
        };
    };
    let float = matches!(value, Value::Number(_)) && text.contains(['.', 'e', 'E']);
    let kind = kind(&value, float);
    if types & STRING == 0 {
        return canonical(text);
    }
    let declared = types & kind != 0 || (kind == INTEGER && types & NUMBER != 0);
    if declared && kind != STRING {
        canonical(text)
    } else {
        python::quoted(text, Style::Compact)
    }
}

pub struct Tools {
    tools: Vec<(String, Value)>,
}

pub type Parameters = (Vec<(String, Types)>, Types);

impl Tools {
    pub fn new(tools: &[Value]) -> Self {
        let named = tools.iter().filter_map(|tool| {
            let function = tool.get("function")?;
            let name = function.get("name")?.as_str()?.to_string();
            Some((
                name,
                function.get("parameters").cloned().unwrap_or(Value::Null),
            ))
        });
        Tools {
            tools: named.collect(),
        }
    }

    pub fn declared(&self, name: &str) -> Option<String> {
        if self.tools.iter().any(|(known, _)| known == name) {
            return Some(name.to_string());
        }
        let folded = name.to_lowercase();
        let mut matches = self
            .tools
            .iter()
            .filter(|(known, _)| known.to_lowercase() == folded);
        match (matches.next(), matches.next()) {
            (Some((known, _)), None) => Some(known.clone()),
            _ => None,
        }
    }

    pub fn of(&self, name: &str) -> Parameters {
        let schema = self.tools.iter().find(|(known, _)| known == name);
        let Some((_, schema)) = schema else {
            return (Vec::new(), None);
        };
        let properties = schema
            .get("properties")
            .and_then(Value::as_object)
            .unwrap_or_default();
        let parameters = properties
            .iter()
            .map(|(key, value)| (key.clone(), types(value, 1)));
        let other = schema
            .get("additionalProperties")
            .and_then(|value| types(value, 1));
        (parameters.collect(), other)
    }
}
