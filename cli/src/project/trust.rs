use json::Value;
use sdk::ports::Files;

pub const TRUSTED: &str = "trusted_folders";
const BROUGHT: [&str; 5] = [
    "skills",
    "agents",
    "hooks",
    "settings.json",
    "settings.local.json",
];

pub fn brings(files: &dyn Files, folders: &[String]) -> bool {
    folders.iter().any(|folder| {
        let folder = folder.trim_end_matches('/');
        BROUGHT.iter().any(|each| {
            let path = format!("{folder}/{}/{each}", toolbox::brand::folder());
            files.exists(&path) || files.list(&path).is_ok_and(|inside| !inside.is_empty())
        })
    })
}

pub fn trusted(config: &Value, root: &str) -> bool {
    let root = root.trim_end_matches('/');
    listed(config).iter().any(|folder| {
        let folder = folder.trim_end_matches('/');
        root == folder || root.starts_with(&format!("{folder}/"))
    })
}

pub fn trusting(config: &Value, root: &str) -> Value {
    let root = root.trim_end_matches('/').to_string();
    let mut folders = listed(config);
    if !folders.contains(&root) {
        folders.push(root);
    }
    let list = Value::Array(folders.into_iter().map(Value::String).collect());
    let mut fields = match config {
        Value::Object(fields) => fields.clone(),
        _ => Vec::new(),
    };
    fields.retain(|(key, _)| key != TRUSTED);
    fields.push((TRUSTED.to_string(), list));
    Value::Object(fields)
}

fn listed(config: &Value) -> Vec<String> {
    let list = config.get(TRUSTED).and_then(Value::as_array);
    let texts = list.into_iter().flatten().filter_map(Value::as_str);
    texts.map(str::to_string).collect()
}

#[cfg(test)]
mod tests;
