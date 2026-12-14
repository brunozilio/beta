use json::Value;

pub const REMINDERS: &str = "reminders";

pub const NAMES: [&str; 21] = [
    "background",
    "context",
    "discovery",
    "files",
    "long",
    "todo",
    "rules",
    "memory",
    "verify",
    "untrusted",
    "pull_request",
    "pushed",
    "worktree",
    "monitor",
    "diagnostics",
    "touches",
    "meter",
    "shell",
    "cron",
    "plans",
    "repl",
];

pub fn reminded(setting: Option<&Value>, name: &str) -> bool {
    match setting {
        Some(Value::Bool(false)) => false,
        Some(Value::Object(fields)) => !fields
            .iter()
            .any(|(key, value)| key == name && *value == Value::Bool(false)),
        _ => true,
    }
}

pub fn switched(setting: Option<&Value>, names: &[&str], name: &str, on: bool) -> Option<Value> {
    let silent = |each: &&str| {
        if *each == name {
            !on
        } else {
            !reminded(setting, each)
        }
    };
    let off: Vec<&str> = names.iter().copied().filter(silent).collect();
    if off.is_empty() {
        return None;
    }
    if off.len() == names.len() {
        return Some(Value::Bool(false));
    }
    let fields = off
        .iter()
        .map(|each| (each.to_string(), Value::Bool(false)));
    Some(Value::Object(fields.collect()))
}

pub fn reminder_problems(setting: Option<&Value>, names: &[&str]) -> Vec<String> {
    let fields = match setting {
        None | Some(Value::Bool(_)) => return Vec::new(),
        Some(Value::Object(fields)) => fields,
        Some(_) => {
            return vec![format!(
                "ignored `{REMINDERS}` in config.json: give false to turn every reminder off, or an object such as {{\"verify\": false}}"
            )];
        }
    };
    let wrong = |(key, value): &(String, Value)| {
        if !names.contains(&key.as_str()) {
            return Some(format!(
                "ignored `{key}` under `{REMINDERS}` in config.json: there is no reminder by that name; use one of: {}",
                names.join(", ")
            ));
        }
        (!matches!(value, Value::Bool(_))).then(|| {
            format!("ignored `{key}` under `{REMINDERS}` in config.json: give true or false")
        })
    };
    fields.iter().filter_map(wrong).collect()
}

#[cfg(test)]
mod tests;
