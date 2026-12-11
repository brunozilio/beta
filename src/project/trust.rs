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
            let path = format!("{folder}/{}/{each}", sys::brand::folder());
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
mod tests {
    use super::{brings, trusted, trusting};
    use json::Value;
    use sdk::ports::Files;
    use testkit::Memory;

    #[test]
    fn a_folder_brings_something_only_with_skills_agents_hooks_or_settings() {
        let files = Memory::default();
        let folders = ["/w".to_string(), "/w/api".to_string()];
        assert!(!brings(&files, &folders));
        files.write("/w/.agents/memory/MEMORY.md", "- a").unwrap();
        files.write("/w/.agents/.gitignore", "*").unwrap();
        assert!(!brings(&files, &folders));
        files
            .write("/w/api/.agents/skills/x/SKILL.md", "---")
            .unwrap();
        assert!(brings(&files, &folders));
    }

    #[test]
    fn a_trusted_folder_covers_the_folders_inside_it_and_trusting_keeps_the_rest() {
        let config = json::parse(r#"{"model":"m","trusted_folders":["/home/ana/work"]}"#)
            .unwrap_or(Value::Null);
        assert!(trusted(&config, "/home/ana/work"));
        assert!(trusted(&config, "/home/ana/work/api/"));
        assert!(!trusted(&config, "/home/ana/workshop"));
        assert!(!trusted(&Value::Null, "/w"));
        let more = trusting(&config, "/srv/app/");
        assert!(trusted(&more, "/srv/app"));
        assert!(trusted(&more, "/home/ana/work"));
        assert_eq!(more.get("model").and_then(Value::as_str), Some("m"));
        let again = trusting(&more, "/srv/app");
        assert_eq!(again, more);
        assert!(trusted(&trusting(&Value::Null, "/w"), "/w"));
    }
}
