use json::Value;
use sdk::ports::Files;

pub const KEYS: [&str; 5] = [
    "connectors",
    "hooks",
    "environment",
    "lsp",
    "worktree_exceptions",
];

#[derive(Debug, Default)]
pub struct Layers {
    pub found: Vec<Value>,
    pub problems: Vec<String>,
}

pub fn layers(files: &dyn Files, folders: &[String]) -> Layers {
    let mut layers = Layers::default();
    for folder in folders {
        let folder = folder.trim_end_matches('/');
        let mut seen = false;
        let mut value = Value::Object(Vec::new());
        let home = toolbox::brand::folder();
        for name in ["settings.json", "settings.local.json"] {
            let path = format!("{folder}/{home}/{name}");
            let Ok(text) = files.read(&path) else {
                continue;
            };
            seen = true;
            match json::parse(&text) {
                Ok(parsed) => value = over(&value, &kept(&parsed, &path, &mut layers.problems)),
                Err(why) => layers
                    .problems
                    .push(format!("ignored {path}: it is not valid JSON ({why})")),
            }
        }
        if seen {
            layers.found.push(placed(value, folder));
        }
    }
    layers
}

pub fn layered(user: &Value, layers: &[Value]) -> Value {
    let lowest_first = layers.iter().rev();
    lowest_first.fold(user.clone(), |value, layer| over(&value, layer))
}

fn kept(parsed: &Value, path: &str, problems: &mut Vec<String>) -> Value {
    let Some(fields) = parsed.as_object() else {
        problems.push(format!("ignored {path}: it must be a JSON object"));
        return Value::Object(Vec::new());
    };
    let mut kept = Vec::new();
    for (key, value) in fields {
        if KEYS.contains(&key.as_str()) {
            kept.push((key.clone(), value.clone()));
        } else {
            problems.push(format!(
                "ignored `{key}` in {path}: a repository sets only connectors, hooks, environment, lsp and worktree_exceptions; the rest stays in each person's own config.json"
            ));
        }
    }
    Value::Object(kept)
}

fn placed(value: Value, folder: &str) -> Value {
    let Value::Object(mut fields) = value else {
        return value;
    };
    for (key, listed) in fields.iter_mut() {
        match (key.as_str(), listed) {
            ("hooks", Value::Array(hooks)) => {
                for hook in hooks.iter_mut() {
                    if let Value::Object(entries) = hook {
                        entries.retain(|(name, _)| name != "folder");
                        entries.push(("folder".to_string(), Value::String(folder.to_string())));
                    }
                }
            }
            ("worktree_exceptions", Value::Array(patterns)) => {
                let texts = patterns.iter().filter_map(Value::as_str);
                *patterns = texts.map(|text| exception(text, folder)).collect();
            }
            _ => {}
        }
    }
    Value::Object(fields)
}

fn exception(pattern: &str, folder: &str) -> Value {
    Value::Object(vec![
        ("folder".to_string(), Value::String(folder.to_string())),
        ("pattern".to_string(), Value::String(pattern.to_string())),
    ])
}

fn over(base: &Value, top: &Value) -> Value {
    let mut fields: Vec<(String, Value)> = base.as_object().unwrap_or_default().to_vec();
    for key in KEYS {
        let Some(high) = top.get(key) else {
            continue;
        };
        let merged = match base.get(key) {
            Some(low) => joined(key, low, high),
            None => high.clone(),
        };
        fields.retain(|(name, _)| name != key);
        fields.push((key.to_string(), merged));
    }
    Value::Object(fields)
}

fn joined(key: &str, low: &Value, high: &Value) -> Value {
    let named = |entry: &Value| {
        entry
            .get("name")
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    match (key, low, high) {
        ("lsp", Value::Object(low), Value::Object(high)) => {
            let mut fields: Vec<(String, Value)> = low.clone();
            fields.retain(|(name, _)| !high.iter().any(|(other, _)| other == name));
            fields.extend(high.iter().cloned());
            Value::Object(fields)
        }
        ("connectors", Value::Array(low), Value::Array(high)) => {
            let taken: Vec<Option<String>> = high.iter().map(named).collect();
            let mut entries: Vec<Value> = low.clone();
            entries.retain(|entry| named(entry).is_none() || !taken.contains(&named(entry)));
            entries.extend(high.iter().cloned());
            Value::Array(entries)
        }
        (_, Value::Array(low), Value::Array(high)) => {
            Value::Array(low.iter().chain(high.iter()).cloned().collect())
        }
        _ => high.clone(),
    }
}

#[cfg(test)]
mod tests;
