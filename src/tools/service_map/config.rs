use std::collections::BTreeMap;

pub type Properties = BTreeMap<String, String>;

pub fn settings_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    (name.starts_with("application") || name.starts_with("bootstrap"))
        && [".yml", ".yaml", ".properties"]
            .iter()
            .any(|end| name.ends_with(end))
}

fn unquoted(value: &str) -> String {
    value
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .to_string()
}

pub fn read(path: &str, text: &str, into: &mut Properties) {
    if path.ends_with(".properties") {
        for line in text.lines().map(str::trim) {
            if line.starts_with('#') || line.starts_with('!') {
                continue;
            }
            if let Some((key, value)) = line.split_once(['=', ':']) {
                into.entry(key.trim().to_string())
                    .or_insert_with(|| unquoted(value));
            }
        }
        return;
    }
    let mut stack: Vec<(usize, String)> = Vec::new();
    for line in text.lines() {
        let code = line.split(" #").next().unwrap_or(line);
        let trimmed = code.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with('-')
            || trimmed == "---"
        {
            continue;
        }
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        let indent = code.len() - code.trim_start().len();
        stack.retain(|(depth, _)| *depth < indent);
        let mut parts: Vec<&str> = stack.iter().map(|(_, part)| part.as_str()).collect();
        parts.push(key.trim());
        let full = parts.join(".");
        let value = unquoted(value);
        match value.is_empty() {
            true => stack.push((indent, key.trim().to_string())),
            false => {
                into.entry(full).or_insert(value);
            }
        }
    }
}

pub fn resolve(raw: &str, properties: &Properties) -> Option<String> {
    let inner = raw.strip_prefix("${")?.strip_suffix('}')?;
    let (key, default) = match inner.split_once(':') {
        Some((key, default)) => (key, Some(default)),
        None => (inner, None),
    };
    properties
        .get(key)
        .cloned()
        .or_else(|| default.map(str::to_string))
        .filter(|value| !value.is_empty() && !value.starts_with("${"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_and_properties_flatten_to_dotted_keys() {
        let mut found = Properties::new();
        read(
            "src/main/resources/application.yml",
            "app:\n  topics:\n    orders: order-created # the main one\n    refunds: \"refunds\"\n  name: billing\nlist:\n  - a\n",
            &mut found,
        );
        read(
            "application-dev.properties",
            "# x\napp.queue=payments\napp.topics.orders=ignored\n",
            &mut found,
        );
        assert_eq!(
            found.get("app.topics.orders").map(String::as_str),
            Some("order-created")
        );
        assert_eq!(
            found.get("app.topics.refunds").map(String::as_str),
            Some("refunds")
        );
        assert_eq!(found.get("app.name").map(String::as_str), Some("billing"));
        assert_eq!(found.get("app.queue").map(String::as_str), Some("payments"));
    }

    #[test]
    fn a_placeholder_takes_its_value_or_its_default() {
        let mut found = Properties::new();
        found.insert("app.topic".into(), "order-created".into());
        assert_eq!(
            resolve("${app.topic}", &found),
            Some("order-created".into())
        );
        assert_eq!(
            resolve("${app.missing:fallback}", &found),
            Some("fallback".into())
        );
        assert_eq!(resolve("${app.missing}", &found), None);
        assert_eq!(resolve("plain", &found), None);
        assert!(settings_file("src/main/resources/application-prod.yaml"));
        assert!(!settings_file("src/app.yml"));
    }
}
