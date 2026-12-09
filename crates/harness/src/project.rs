use crate::codec::text;
use crate::hooks::{self, Hook};
use json::Value;
use sdk::ports::Files;

const KNOWN: [&str; 4] = ["model", "effort", "providers", "hooks"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Given {
    pub provider: String,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Project {
    pub model: String,
    pub effort: String,
    pub hooks: Vec<Hook>,
    pub settings: Vec<Given>,
    pub text: String,
}

fn settings(value: &Value) -> Result<Vec<Given>, String> {
    let Some(providers) = value.get("providers") else {
        return Ok(Vec::new());
    };
    let wrong =
        || "`providers` must hold one table per provider, like [providers.grok-subscription]";
    let mut all = Vec::new();
    for (id, table) in providers.as_object().ok_or_else(wrong)? {
        for (key, value) in table.as_object().ok_or_else(wrong)? {
            let value = value.as_str().ok_or_else(|| {
                format!("the setting `{key}` of {id} must be text between quotes")
            })?;
            all.push(Given {
                provider: id.clone(),
                key: key.clone(),
                value: value.to_string(),
            });
        }
    }
    Ok(all)
}

fn read(source: &str) -> Result<Project, String> {
    let value = toml::parse(source)?;
    let fields = value.as_object().unwrap_or_default();
    if let Some((name, _)) = fields
        .iter()
        .find(|(name, _)| !KNOWN.contains(&name.as_str()))
    {
        return Err(format!(
            "`{name}` is not a setting; use {}",
            KNOWN.join(", ")
        ));
    }
    Ok(Project {
        model: text(&value, "model").to_string(),
        effort: text(&value, "effort").to_string(),
        hooks: hooks::parse(value.get("hooks"))?,
        settings: settings(&value)?,
        text: source.to_string(),
    })
}

impl Project {
    pub fn load(files: &dyn Files, path: &str) -> Result<Option<Project>, String> {
        if !files.exists(path) {
            return Ok(None);
        }
        let project = read(&files.read(path)?).map_err(|error| format!("{path}: {error}"))?;
        let empty = Project {
            text: project.text.clone(),
            ..Project::default()
        };
        Ok((project != empty).then_some(project))
    }
}

#[cfg(test)]
mod tests {
    use super::Project;
    use crate::hooks::When;
    use sdk::ports::Files;
    use testkit::Memory;

    const PATH: &str = "/work/config.toml";

    fn loaded(text: &str) -> Result<Option<Project>, String> {
        let files = Memory::default();
        files.write(PATH, text).unwrap();
        Project::load(&files, PATH)
    }

    #[test]
    fn the_model_the_effort_provider_settings_and_hooks_are_read() {
        let text = "model = \"lines:m1\"\neffort = \"high\"\n\n[providers.lines]\napi = \"http://local\"\n\n[[hooks]]\non = \"stop\"\ncommand = \"make check\"\n";
        let project = loaded(text).unwrap().unwrap();
        assert_eq!(
            (project.model.as_str(), project.effort.as_str()),
            ("lines:m1", "high")
        );
        let given = &project.settings[0];
        assert_eq!(
            (
                given.provider.as_str(),
                given.key.as_str(),
                given.value.as_str()
            ),
            ("lines", "api", "http://local")
        );
        assert!(project.hooks[0].matches(When::Stop, None));
        assert_eq!(project.text, text);
    }

    #[test]
    fn a_missing_file_or_one_with_only_comments_changes_nothing() {
        assert_eq!(Project::load(&Memory::default(), PATH), Ok(None));
        assert_eq!(loaded("# model = \"lines:m1\"\n"), Ok(None));
    }

    #[test]
    fn a_mistake_names_the_file_and_the_fix() {
        let unknown = loaded("modle = \"x\"\n").unwrap_err();
        assert!(
            unknown.starts_with(PATH) && unknown.contains("model, effort"),
            "{unknown}"
        );
        assert!(loaded("model = lines\n").unwrap_err().contains("line 1"));
        assert!(
            loaded("[providers.lines]\nretries = 3\n")
                .unwrap_err()
                .contains("between quotes")
        );
        assert!(
            loaded("providers = \"lines\"\n")
                .unwrap_err()
                .contains("[providers.")
        );
        assert!(
            loaded("[[hooks]]\non = \"never\"\ncommand = \"x\"\n")
                .unwrap_err()
                .contains("before_tool")
        );
    }
}
