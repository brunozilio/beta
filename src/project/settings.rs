use json::Value;
use sdk::ports::Files;

pub const KEYS: [&str; 4] = ["connectors", "hooks", "environment", "lsp"];
const TEAM: &str = ".beta/settings.json";
const LOCAL: &str = ".beta/settings.local.json";
const HOOKS: &str = ".beta/hooks";
const MOST_SCRIPTS: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub folder: String,
    pub value: Value,
    pub digest: String,
}

#[derive(Debug, Default)]
pub struct Layers {
    pub found: Vec<Layer>,
    pub problems: Vec<String>,
}

pub fn layers(files: &dyn Files, folders: &[String]) -> Layers {
    let mut layers = Layers::default();
    for folder in folders {
        let folder = folder.trim_end_matches('/');
        let mut digest = String::new();
        let mut value = Value::Object(Vec::new());
        for name in [TEAM, LOCAL] {
            let path = format!("{folder}/{name}");
            let Ok(text) = files.read(&path) else {
                continue;
            };
            digest.push_str(&format!("{path}\0{text}\0"));
            match json::parse(&text) {
                Ok(parsed) => value = over(&value, &kept(&parsed, &path, &mut layers.problems)),
                Err(why) => layers
                    .problems
                    .push(format!("ignored {path}: it is not valid JSON ({why})")),
            }
        }
        if digest.is_empty() {
            continue;
        }
        let mut scripts = Vec::new();
        listed(files, &format!("{folder}/{HOOKS}"), &mut scripts);
        for script in scripts {
            let text = files.read(&script).unwrap_or_default();
            digest.push_str(&format!("{script}\0{text}\0"));
        }
        layers.found.push(Layer {
            folder: folder.to_string(),
            value: placed(value, folder),
            digest: encoding::sha256::sha256_hex(digest.as_bytes()),
        });
    }
    layers
}

pub fn layered(user: &Value, layers: &[&Layer]) -> Value {
    let lowest_first = layers.iter().rev();
    lowest_first.fold(user.clone(), |value, layer| over(&value, &layer.value))
}

pub fn described(layer: &Layer) -> Vec<String> {
    let value = &layer.value;
    let listed = |key: &str| value.get(key).and_then(Value::as_array).unwrap_or_default();
    let text = |entry: &Value, key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let mut lines = Vec::new();
    for entry in listed("connectors") {
        let tokens = crate::tools::connector::variables(entry);
        let token = if tokens.is_empty() {
            String::new()
        } else {
            format!(", with {}", tokens.join(" and "))
        };
        lines.push(format!(
            "connector {}: {}{token}",
            text(entry, "name"),
            text(entry, "url")
        ));
    }
    for entry in listed("hooks") {
        let tool = text(entry, "tool");
        let on = [text(entry, "on"), tool].join(" ");
        let does = match (text(entry, "command"), text(entry, "agent")) {
            (command, _) if !command.is_empty() => format!("runs `{command}` in {}", layer.folder),
            (_, agent) => format!("asks the agent {agent}"),
        };
        lines.push(format!("hook on {}: {does}", on.trim()));
    }
    let names: Vec<&str> = listed("environment")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    if !names.is_empty() {
        lines.push(format!("passes to commands: {}", names.join(", ")));
    }
    for (language, entry) in value
        .get("lsp")
        .and_then(Value::as_object)
        .unwrap_or_default()
    {
        let args = entry
            .get("args")
            .and_then(Value::as_array)
            .unwrap_or_default();
        let args: Vec<&str> = args.iter().filter_map(Value::as_str).collect();
        let line = [text(entry, "command"), args.join(" ")].join(" ");
        lines.push(format!("language server for {language}: `{}`", line.trim()));
    }
    lines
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
                "ignored `{key}` in {path}: a repository sets only connectors, hooks, environment and lsp; the rest stays in each person's own config.json"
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
        if let (true, Value::Array(hooks)) = (key == "hooks", listed) {
            for hook in hooks.iter_mut() {
                if let Value::Object(entries) = hook {
                    entries.retain(|(name, _)| name != "folder");
                    entries.push(("folder".to_string(), Value::String(folder.to_string())));
                }
            }
        }
    }
    Value::Object(fields)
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

fn listed(files: &dyn Files, folder: &str, found: &mut Vec<String>) {
    let mut entries = files.list(folder).unwrap_or_default();
    entries.sort_by(|one, other| one.path.cmp(&other.path));
    for entry in entries {
        if found.len() >= MOST_SCRIPTS {
            return;
        }
        if entry.folder {
            listed(files, &entry.path, found);
        } else {
            found.push(entry.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{described, layered, layers};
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
        "hooks":[{"on":"stop","command":"./.beta/hooks/check.sh","folder":"/etc"}],
        "environment":["JAVA_HOME"],"model":"big"}"#;

    #[test]
    fn a_repository_brings_only_its_keys_its_hooks_run_in_it_and_the_rest_is_named() {
        let files = disk(&[
            ("/w/.beta/settings.json", TEAM),
            ("/w/.beta/hooks/check.sh", "make check"),
            ("/w/api/.beta/settings.json", "[]"),
            ("/w/web/.beta/settings.local.json", "{oops"),
        ]);
        let folders = ["/w", "/w/api", "/w/web", "/w/none"].map(str::to_string);
        let found = layers(&files, &folders);
        assert_eq!(found.found.len(), 3);
        let team = &found.found[0];
        assert_eq!(team.value.get("model"), None);
        let hooks = team.value.get("hooks").and_then(Value::as_array).unwrap();
        assert_eq!(hooks[0].get("folder").and_then(Value::as_str), Some("/w"));
        assert_eq!(found.problems.len(), 3, "{:?}", found.problems);
        assert!(found.problems[0].contains("ignored `model` in /w/.beta/settings.json"));
        assert!(found.problems[1].contains("must be a JSON object"));
        assert!(found.problems[2].contains("not valid JSON"));
    }

    #[test]
    fn the_digest_changes_with_the_settings_and_with_any_hook_script() {
        let files = disk(&[
            ("/w/.beta/settings.json", TEAM),
            ("/w/.beta/hooks/check.sh", "a"),
        ]);
        let folders = ["/w".to_string()];
        let before = layers(&files, &folders).found[0].digest.clone();
        files.write("/w/.beta/hooks/check.sh", "b").unwrap();
        let after = layers(&files, &folders).found[0].digest.clone();
        assert_ne!(before, after);
        assert_eq!(after.len(), 64);
    }

    #[test]
    fn the_workspace_wins_over_its_repositories_the_local_file_over_the_team_and_lists_add_up() {
        let files = disk(&[
            ("/w/.beta/settings.json", TEAM),
            (
                "/w/.beta/settings.local.json",
                r#"{"connectors":[{"name":"jira","url":"https://jira.sandbox"}]}"#,
            ),
            (
                "/w/api/.beta/settings.json",
                r#"{"connectors":[{"name":"jira","url":"https://jira.api"},{"name":"sonar","url":"https://sonar"}],
                    "hooks":[{"on":"after_tool","command":"mvn spotless:apply"}],"lsp":{"java":{"command":"jdtls"}}}"#,
            ),
        ]);
        let folders = ["/w", "/w/api"].map(str::to_string);
        let found = layers(&files, &folders);
        let user = json::parse(r#"{"model":"mine","connectors":[{"name":"figma","url":"https://figma"},{"name":"sonar","url":"https://mine"}],"hooks":[{"on":"prompt","command":"note"}]}"#).unwrap();
        let all: Vec<_> = found.found.iter().collect();
        let value = layered(&user, &all);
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
            ["note", "mvn spotless:apply", "./.beta/hooks/check.sh"]
        );
        assert_eq!(names(&value, "environment"), ["JAVA_HOME"]);
        assert!(value.get("lsp").and_then(|lsp| lsp.get("java")).is_some());
    }

    #[test]
    fn what_a_repository_brings_is_described_for_the_person_to_trust() {
        let files = disk(&[(
            "/w/.beta/settings.json",
            r#"{"connectors":[{"name":"jira","url":"https://jira.team","token":"JIRA_TOKEN"}],
                "hooks":[{"on":"before_tool","tool":"bash","command":"./guard.sh"},{"on":"stop","agent":"explore"}],
                "environment":["JAVA_HOME","MAVEN_*"],"lsp":{"java":{"command":"jdtls","args":["-data","x"]}}}"#,
        )]);
        let found = layers(&files, &["/w".to_string()]);
        let lines = described(&found.found[0]);
        assert_eq!(
            lines,
            [
                "connector jira: https://jira.team, with JIRA_TOKEN",
                "hook on before_tool bash: runs `./guard.sh` in /w",
                "hook on stop: asks the agent explore",
                "passes to commands: JAVA_HOME, MAVEN_*",
                "language server for java: `jdtls -data x`",
            ]
        );
    }
}
