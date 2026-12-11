use super::startup::checkouts;
use builtin::project::settings::{self, Layers};
use builtin::tools::environment::Passed;
use json::Value;
use sdk::ports::{Files, Store};
use std::env;
use std::path::Path;

pub struct Prepared {
    pub root: String,
    pub config: Value,
    pub hooks: Value,
    pub problems: Vec<String>,
    pub passed: Passed,
}

pub struct Laid {
    pub config: Value,
    pub hooks: Value,
    pub problems: Vec<String>,
}

pub fn folders(files: &dyn Files, root: &str) -> Vec<String> {
    let root = files.real(root);
    let others = checkouts(files, &root)
        .into_iter()
        .filter(|each| *each != root);
    std::iter::once(root.clone()).chain(others).collect()
}

pub fn laid(files: &dyn Files, root: &str, user: &Value) -> Laid {
    let Layers { found, problems } = settings::layers(files, &folders(files, root));
    let only = settings::layered(&Value::Null, &found);
    Laid {
        config: settings::layered(user, &found),
        hooks: only
            .get("hooks")
            .cloned()
            .unwrap_or(Value::Array(Vec::new())),
        problems,
    }
}

pub fn environment(config: &Value, variables: Vec<(String, String)>) -> Result<Passed, String> {
    let withheld = commands::views::connectors::secrets();
    builtin::tools::environment::passed(config, &withheld, variables)
}

pub fn prepare(store: &dyn Store, home: &str) -> Result<Prepared, String> {
    local::private_folder(Path::new(home))?;
    let root = env::current_dir()
        .map_err(|error| format!("the current folder is not readable: {error}"))?;
    let root = root.to_string_lossy().into_owned();
    let user = store.config()?.unwrap_or(Value::Null);
    let Laid {
        config,
        hooks,
        problems,
    } = laid(&local::files::Files, &root, &user);
    let passed = environment(&config, variables())?;
    Ok(Prepared {
        root,
        config,
        hooks,
        problems,
        passed,
    })
}

fn variables() -> Vec<(String, String)> {
    let all = env::vars_os();
    let text =
        all.filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)));
    text.collect()
}

#[cfg(test)]
mod tests {
    use super::{environment, folders, laid};
    use json::Value;
    use sdk::ports::Files;
    use testkit::Memory;

    const TEAM: &str = r#"{"connectors":[{"name":"jira","url":"https://jira.team","token":"JIRA_TOKEN"}],
        "hooks":[{"on":"stop","command":"./check.sh"}],"environment":["JAVA_HOME"]}"#;

    fn workspace() -> Memory {
        let files = Memory::default();
        for (path, text) in [
            ("/w/.git/HEAD", ""),
            (&sys::brand::fill("/w/{folder}/settings.json"), TEAM),
            ("/w/api/.git", "gitdir: ../.git/modules/api"),
            (
                &sys::brand::fill("/w/api/{folder}/settings.json"),
                r#"{"hooks":[{"on":"stop","command":"mvn verify"}],"model":"x"}"#,
            ),
            (
                &sys::brand::fill("/w/notes/{folder}/settings.json"),
                r#"{"hooks":[{"on":"stop","command":"no"}]}"#,
            ),
        ] {
            files.write(path, text).unwrap();
        }
        files
    }

    #[test]
    fn the_workspace_comes_first_and_only_its_repositories_follow() {
        assert_eq!(folders(&workspace(), "/w"), ["/w", "/w/api"]);
    }

    #[test]
    fn the_settings_of_every_repository_are_laid_over_the_person_s_own() {
        let user =
            json::parse(r#"{"model":"mine","hooks":[{"on":"prompt","command":"note"}]}"#).unwrap();
        let laid = laid(&workspace(), "/w", &user);
        assert_eq!(
            laid.config.get("model").and_then(Value::as_str),
            Some("mine")
        );
        assert!(laid.config.get("connectors").is_some());
        let hooks = laid.hooks.as_array().unwrap_or_default();
        let at = |index: usize, key: &str| hooks[index].get(key).and_then(Value::as_str);
        assert_eq!(hooks.len(), 2);
        assert_eq!(
            (at(0, "command"), at(0, "folder")),
            (Some("mvn verify"), Some("/w/api"))
        );
        assert_eq!(
            (at(1, "command"), at(1, "folder")),
            (Some("./check.sh"), Some("/w"))
        );
        assert_eq!(laid.problems.len(), 1);
        assert!(laid.problems[0].contains(&sys::brand::fill(
            "ignored `model` in /w/api/{folder}/settings.json"
        )));
    }

    #[test]
    fn a_repository_s_connector_token_never_reaches_a_command_and_its_variables_do() {
        let laid = laid(&workspace(), "/w", &Value::Null);
        let variables = vec![
            ("JIRA_TOKEN".to_string(), "s3cret".to_string()),
            ("JAVA_HOME".to_string(), "/jdk".to_string()),
        ];
        let passed = environment(&laid.config, variables).unwrap();
        assert_eq!(
            passed.variables,
            vec![("JAVA_HOME".to_string(), "/jdk".to_string())]
        );
    }
}
