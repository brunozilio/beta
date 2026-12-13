use json::Value;

const LARGEST: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub name: String,
    pub document: String,
}

impl Written {
    pub fn new(name: &str, document: &str) -> Written {
        Written {
            name: name.to_string(),
            document: document.to_string(),
        }
    }
}

pub fn put(listed: &[Written]) -> Value {
    let each = |written: &Written| {
        Value::Object(vec![
            ("name".to_string(), Value::String(written.name.clone())),
            (
                "document".to_string(),
                Value::String(written.document.clone()),
            ),
        ])
    };
    Value::Array(listed.iter().map(each).collect())
}

pub fn taken(answer: &Value, key: &str) -> Result<Vec<Written>, String> {
    let Some(found) = answer.get(key) else {
        return Ok(Vec::new());
    };
    let listed = found
        .as_array()
        .ok_or_else(|| format!("{key}: expected a list of {{name, document}}"))?;
    listed.iter().map(|each| one(each, key)).collect()
}

fn one(entry: &Value, key: &str) -> Result<Written, String> {
    let text = |field: &str| entry.get(field).and_then(Value::as_str);
    let (Some(name), Some(document)) = (text("name"), text("document")) else {
        return Err(format!(
            "{key}: every entry needs a `name` and a `document` text"
        ));
    };
    if document.len() > LARGEST {
        return Err(format!(
            "{key}: {name} is larger than {} KB",
            LARGEST / 1024
        ));
    }
    Ok(Written::new(name, document))
}

#[cfg(test)]
mod tests;
