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
        let home = sys::brand::folder();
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
mod tests {
    use super::{layered, layers};
    use json::Value;
    use sdk::ports::Files;
    use testkit::Memory;

    fn disk(entries: &[(&str, &str)]) -> Memory {
        let files = Memory::default();
        for (path, text) in entries {
            files.write(path, text).unwrap();
        }
        files
    }

    fn names(value: &Value, key: &str) -> Vec<String> {
        let listed = value.get(key).and_then(Value::as_array).unwrap_or_default();
        let name = |entry: &Value| {
            let found = entry
                .get("name")
                .or(entry.get("command"))
                .and_then(Value::as_str);
            found.or(entry.as_str()).unwrap_or_default().to_string()
        };
        listed.iter().map(name).collect()
    }

    const TEAM: &str = r#"{"connectors":[{"name":"jira","url":"https://jira.team","token":"JIRA_TOKEN"}],
        "hooks":[{"on":"stop","command":"./hooks/check.sh","folder":"/etc"}],
        "environment":["JAVA_HOME"],"model":"big"}"#;

    #[test]
    fn a_repository_brings_only_its_keys_its_hooks_run_in_it_and_the_rest_is_named() {
        let files = disk(&[
            (&sys::brand::fill("/w/{folder}/settings.json"), TEAM),
            (
                &sys::brand::fill("/w/{folder}/hooks/check.sh"),
                "make check",
            ),
            (&sys::brand::fill("/w/api/{folder}/settings.json"), "[]"),
            (
                &sys::brand::fill("/w/web/{folder}/settings.local.json"),
                "{oops",
            ),
        ]);
        let folders = ["/w", "/w/api", "/w/web", "/w/none"].map(str::to_string);
        let found = layers(&files, &folders);
        assert_eq!(found.found.len(), 3);
        let team = &found.found[0];
        assert_eq!(team.get("model"), None);
        let hooks = team.get("hooks").and_then(Value::as_array).unwrap();
        assert_eq!(hooks[0].get("folder").and_then(Value::as_str), Some("/w"));
        assert_eq!(found.problems.len(), 3, "{:?}", found.problems);
        assert!(found.problems[0].contains(&sys::brand::fill(
            "ignored `model` in /w/{folder}/settings.json"
        )));
        assert!(found.problems[1].contains("must be a JSON object"));
        assert!(found.problems[2].contains("not valid JSON"));
    }

    #[test]
    fn the_workspace_wins_over_its_repositories_the_local_file_over_the_team_and_lists_add_up() {
        let files = disk(&[
            (&sys::brand::fill("/w/{folder}/settings.json"), TEAM),
            (
                &sys::brand::fill("/w/{folder}/settings.local.json"),
                r#"{"connectors":[{"name":"jira","url":"https://jira.sandbox"}]}"#,
            ),
            (
                &sys::brand::fill("/w/api/{folder}/settings.json"),
                r#"{"connectors":[{"name":"jira","url":"https://jira.api"},{"name":"sonar","url":"https://sonar"}],
                    "hooks":[{"on":"after_tool","command":"mvn spotless:apply"}],"lsp":{"java":{"command":"jdtls"}}}"#,
            ),
        ]);
        let folders = ["/w", "/w/api"].map(str::to_string);
        let found = layers(&files, &folders);
        let user = json::parse(r#"{"model":"mine","connectors":[{"name":"figma","url":"https://figma"},{"name":"sonar","url":"https://mine"}],"hooks":[{"on":"prompt","command":"note"}]}"#).unwrap();
        let value = layered(&user, &found.found);
        assert_eq!(value.get("model").and_then(Value::as_str), Some("mine"));
        assert_eq!(names(&value, "connectors"), ["figma", "sonar", "jira"]);
        let connectors = value.get("connectors").and_then(Value::as_array).unwrap();
        let url = |at: usize| connectors[at].get("url").and_then(Value::as_str);
        assert_eq!(
            (url(1), url(2)),
            (Some("https://sonar"), Some("https://jira.sandbox"))
        );
        assert_eq!(
            names(&value, "hooks"),
            ["note", "mvn spotless:apply", "./hooks/check.sh"]
        );
        assert_eq!(names(&value, "environment"), ["JAVA_HOME"]);
        assert!(value.get("lsp").and_then(|lsp| lsp.get("java")).is_some());
    }

    #[test]
    fn a_repository_exception_is_tied_to_its_own_folder_and_added_to_the_user_ones() {
        let files = disk(&[
            (
                &sys::brand::fill("/w/api/{folder}/settings.json"),
                r#"{"worktree_exceptions":["notes.md",{"folder":"/etc","pattern":"passwd"}]}"#,
            ),
            (
                &sys::brand::fill("/w/web/{folder}/settings.local.json"),
                r#"{"worktree_exceptions":["docs/**"]}"#,
            ),
        ]);
        let folders = ["/w/api", "/w/web"].map(str::to_string);
        let found = layers(&files, &folders);
        assert!(found.problems.is_empty(), "{:?}", found.problems);
        let user = json::parse(r#"{"worktree_exceptions":["test.txt"]}"#).unwrap();
        let value = layered(&user, &found.found);
        let listed = value
            .get("worktree_exceptions")
            .and_then(Value::as_array)
            .unwrap();
        let shown: Vec<String> = listed.iter().map(Value::to_json).collect();
        assert_eq!(
            shown,
            [
                r#""test.txt""#,
                r#"{"folder":"/w/web","pattern":"docs/**"}"#,
                r#"{"folder":"/w/api","pattern":"notes.md"}"#,
            ]
        );
    }
}
