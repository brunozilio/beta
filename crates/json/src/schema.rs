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
mod tests {
    use super::{Schema, optional, required};
    use crate::parse;

    #[test]
    fn a_declared_schema_is_written_as_given_and_checks_required_keys() {
        let declared =
            parse(r#"{"type":"object","properties":{"a":{"type":"number"}},"required":["a"]}"#)
                .unwrap();
        let schema = Schema::Declared(Box::new(declared.clone()));
        assert_eq!(schema.to_json(), declared);
        assert!(schema.validate(&parse(r#"{"a":1.5}"#).unwrap()).is_ok());
        assert_eq!(
            schema.validate(&parse("{}").unwrap()).unwrap_err(),
            "a is required"
        );
        assert!(schema.validate(&parse("[]").unwrap()).is_err());
    }

    fn read_schema() -> Schema {
        Schema::Object(vec![
            required("path", Schema::String, "file path"),
            optional("limit", Schema::Integer, "max lines"),
        ])
    }

    #[test]
    fn accepts_valid_arguments() {
        let value = parse(r#"{"path": "a.txt", "limit": 3}"#).unwrap();
        assert!(read_schema().validate(&value).is_ok());
    }

    #[test]
    fn names_the_bad_or_missing_field() {
        let missing = parse("{}").unwrap();
        assert_eq!(
            read_schema().validate(&missing).unwrap_err(),
            "path is required"
        );
        let wrong = parse(r#"{"path": "a", "limit": 1.5}"#).unwrap();
        assert_eq!(
            read_schema().validate(&wrong).unwrap_err(),
            "limit: expected an integer"
        );
    }

    #[test]
    fn list_checks_its_length_and_writes_the_bounds() {
        let list = Schema::List(Box::new(Schema::String), 2, 3);
        assert!(list.validate(&parse(r#"["a","b"]"#).unwrap()).is_ok());
        assert_eq!(
            list.validate(&parse(r#"["a","b","c","d"]"#).unwrap())
                .unwrap_err(),
            "has 4 items; give 2 to 3"
        );
        assert_eq!(
            list.validate(&parse(r#"["a",1]"#).unwrap()).unwrap_err(),
            "item 1: expected a string"
        );
        let json = list.to_json().to_json();
        assert!(json.contains(r#""minItems":2,"maxItems":3"#));
    }

    #[test]
    fn writes_json_schema_with_required_list() {
        let json = read_schema().to_json().to_json();
        assert!(json.contains(r#""required":["path"]"#));
        assert!(json.contains(r#""limit":{"type":"integer","description":"max lines"}"#));
    }
}
