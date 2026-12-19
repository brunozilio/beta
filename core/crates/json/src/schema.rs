use crate::Value;

#[derive(Debug, Clone)]
pub enum Schema {
    String,
    Integer,
    Boolean,
    Object(Vec<Field>),
    Array(Box<Schema>),
    List(Box<Schema>, usize, usize),
    Choice(&'static [&'static str]),
    Declared(Box<Value>),
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub schema: Schema,
    pub required: bool,
    pub description: &'static str,
}

pub fn required(name: &str, schema: Schema, description: &'static str) -> Field {
    Field {
        name: name.into(),
        schema,
        required: true,
        description,
    }
}

pub fn optional(name: &str, schema: Schema, description: &'static str) -> Field {
    Field {
        name: name.into(),
        schema,
        required: false,
        description,
    }
}

impl Schema {
    pub fn validate(&self, value: &Value) -> Result<(), String> {
        match (self, value) {
            (Schema::String, Value::String(_)) => Ok(()),
            (Schema::Integer, Value::Number(n)) if n.fract() == 0.0 => Ok(()),
            (Schema::Boolean, Value::Bool(_)) => Ok(()),
            (Schema::Object(fields), Value::Object(_)) => validate_fields(fields, value),
            (Schema::Array(item), Value::Array(items)) => validate_items(item, items),
            (Schema::List(item, min, max), Value::Array(items)) => {
                if !(*min..=*max).contains(&items.len()) {
                    return Err(format!("has {} items; give {min} to {max}", items.len()));
                }
                validate_items(item, items)
            }
            (Schema::Declared(declared), Value::Object(_)) => validate_declared(declared, value),
            (Schema::Choice(options), Value::String(text)) => {
                if options.contains(&text.as_str()) {
                    Ok(())
                } else {
                    Err(format!("must be one of {}", options.join(", ")))
                }
            }
            _ => Err(format!("expected {}", self.name())),
        }
    }

    pub fn coerced(&self, value: &Value) -> Option<Value> {
        match (self, value) {
            (Schema::Boolean, Value::String(text)) => match text.trim() {
                "true" => Some(Value::Bool(true)),
                "false" => Some(Value::Bool(false)),
                _ => None,
            },
            (Schema::Integer, Value::String(text)) => text
                .trim()
                .parse::<i64>()
                .ok()
                .map(|number| Value::Number(number as f64)),
            (Schema::Object(fields), Value::Object(entries)) => coerced_fields(fields, entries),
            (Schema::Array(item) | Schema::List(item, ..), Value::Array(items)) => {
                coerced_items(item, items)
            }
            _ => None,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Schema::String => "a string",
            Schema::Integer => "an integer",
            Schema::Boolean => "a boolean",
            Schema::Object(_) | Schema::Declared(_) => "an object",
            Schema::Array(_) | Schema::List(..) => "an array",
            Schema::Choice(_) => "a string",
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Schema::Declared(declared) => declared.as_ref().clone(),
            Schema::String => typed("string"),
            Schema::Integer => typed("integer"),
            Schema::Boolean => typed("boolean"),
            Schema::Object(fields) => object_json(fields),
            Schema::Array(item) => Value::Object(vec![
                ("type".into(), Value::String("array".into())),
                ("items".into(), item.to_json()),
            ]),
            Schema::List(item, min, max) => Value::Object(vec![
                ("type".into(), Value::String("array".into())),
                ("items".into(), item.to_json()),
                ("minItems".into(), Value::Number(*min as f64)),
                ("maxItems".into(), Value::Number(*max as f64)),
            ]),
            Schema::Choice(options) => Value::Object(vec![
                ("type".into(), Value::String("string".into())),
                (
                    "enum".into(),
                    Value::Array(options.iter().map(|o| Value::String((*o).into())).collect()),
                ),
            ]),
        }
    }
}

fn validate_declared(declared: &Value, value: &Value) -> Result<(), String> {
    let required = declared
        .get("required")
        .and_then(Value::as_array)
        .unwrap_or(&[]);
    for name in required.iter().filter_map(Value::as_str) {
        if value.get(name).is_none() {
            return Err(format!("{name} is required"));
        }
    }
    Ok(())
}

fn typed(kind: &str) -> Value {
    Value::Object(vec![("type".into(), Value::String(kind.into()))])
}

fn object_json(fields: &[Field]) -> Value {
    let properties = fields
        .iter()
        .map(|f| {
            let Value::Object(mut entry) = f.schema.to_json() else {
                return (f.name.clone(), Value::Null);
            };
            entry.push(("description".into(), Value::String(f.description.into())));
            (f.name.clone(), Value::Object(entry))
        })
        .collect();
    let required = fields
        .iter()
        .filter(|f| f.required)
        .map(|f| Value::String(f.name.clone()))
        .collect();
    Value::Object(vec![
        ("type".into(), Value::String("object".into())),
        ("properties".into(), Value::Object(properties)),
        ("required".into(), Value::Array(required)),
    ])
}

fn coerced_fields(fields: &[Field], entries: &[(String, Value)]) -> Option<Value> {
    let mut changed = false;
    let fitted = entries
        .iter()
        .map(|(name, value)| {
            let field = fields.iter().find(|field| &field.name == name);
            match field.and_then(|field| field.schema.coerced(value)) {
                Some(fixed) => {
                    changed = true;
                    (name.clone(), fixed)
                }
                None => (name.clone(), value.clone()),
            }
        })
        .collect();
    changed.then_some(Value::Object(fitted))
}

fn coerced_items(item: &Schema, items: &[Value]) -> Option<Value> {
    let mut changed = false;
    let fitted = items
        .iter()
        .map(|value| match item.coerced(value) {
            Some(fixed) => {
                changed = true;
                fixed
            }
            None => value.clone(),
        })
        .collect();
    changed.then_some(Value::Array(fitted))
}

fn validate_items(item: &Schema, items: &[Value]) -> Result<(), String> {
    items
        .iter()
        .enumerate()
        .try_for_each(|(i, v)| item.validate(v).map_err(|e| format!("item {i}: {e}")))
}

fn validate_fields(fields: &[Field], value: &Value) -> Result<(), String> {
    for field in fields {
        match value.get(&field.name) {
            None if field.required => return Err(format!("{} is required", field.name)),
            None => {}
            Some(v) => field
                .schema
                .validate(v)
                .map_err(|e| format!("{}: {e}", field.name))?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
