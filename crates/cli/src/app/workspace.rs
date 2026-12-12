use super::startup::{checkouts, everything};
use builtin::project::settings::{self, Layers};
use builtin::tools::environment::Passed;
use builtin::tools::lsp::bundle::Bundled;
use builtin::tools::{coauthor, connector, run_command};
use harness::{Host, Session};
use json::Value;
use sdk::Provider;
use sdk::ports::{Files, Store};
use sdk::settings::TOKEN_VARIABLE;
use std::env;
use std::path::Path;
use std::sync::Arc;

pub struct Prepared {
    pub root: String,
    pub folders: Vec<String>,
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

pub fn repositories(files: &dyn Files, root: &str, trusted: bool) -> Vec<String> {
    match trusted {
        true => folders(files, root),
        false => Vec::new(),
    }
}

pub fn laid(files: &dyn Files, folders: &[String], user: &Value) -> Laid {
    let Layers { found, problems } = settings::layers(files, folders);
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

pub fn environment(
    config: &Value,
    withheld: &[String],
    variables: Vec<(String, String)>,
) -> Result<Passed, String> {
    let withheld: Vec<&str> = withheld.iter().map(String::as_str).collect();
    builtin::tools::environment::passed(config, &withheld, variables)
}

pub fn lent(providers: &[Arc<dyn Provider>], configs: &[&Value]) -> Vec<String> {
    let named = |provider: &Arc<dyn Provider>| {
        let id = provider.info().id;
        let schema = provider.settings().iter();
        let default = schema.filter(|setting| setting.key == TOKEN_VARIABLE);
        let given = configs.iter().filter_map(move |config| {
            let own = config.get("settings").and_then(|all| all.get(id));
            own.and_then(|own| own.get(TOKEN_VARIABLE))
                .and_then(Value::as_str)
        });
        default.map(|setting| setting.default).chain(given)
    };
    let names = providers.iter().flat_map(named);
    names
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn current() -> Result<String, String> {
    let root = env::current_dir()
        .map_err(|error| format!("the current folder is not readable: {error}"))?;
    Ok(root.to_string_lossy().into_owned())
}

pub fn prepare(
    store: &dyn Store,
    home: &str,
    (providers, secrets): (&[Arc<dyn Provider>], &[String]),
    (root, trusted): (String, bool),
) -> Result<Prepared, String> {
    local::private_folder(Path::new(home))?;
    let user = store.config()?.unwrap_or(Value::Null);
    let folders = repositories(&local::files::Files, &root, trusted);
    let Laid {
        config,
        hooks,
        problems,
    } = laid(&local::files::Files, &folders, &user);
    let mut withheld = lent(providers, &[&user, &config]);
    withheld.extend_from_slice(secrets);
    let mut passed = environment(&config, &withheld, variables())?;
    let mut problems = problems;
    let shell = local::shell::Shell::new(passed.variables.clone());
    match coauthor::install(&local::files::Files, &shell, home) {
        Ok(folder) => coauthor::hooked(&mut passed.variables, &folder),
        Err(problem) => problems.push(problem),
    }
    Ok(Prepared {
        root,
        folders,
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

pub(crate) fn session<'a>(
    providers: Vec<Arc<dyn Provider>>,
    services: &connector::Shared,
    host: &'a Host<'a>,
    prepared: &Prepared,
) -> Result<(Session<'a>, Bundled, Vec<String>, run_command::Queue), String> {
    let folders = (&prepared.config, prepared.folders.as_slice());
    let (mut parts, languages, problems) = everything(providers, services, host, folders)?;
    let (tool, commands) = run_command::tool();
    parts.tools.push(tool);
    let mut session = Session::open(parts, host)?;
    session.add_hooks(&prepared.hooks)?;
    Ok((session, languages, problems, commands))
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
        let laid = laid(&workspace(), &folders(&workspace(), "/w"), &user);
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
        let laid = laid(&workspace(), &folders(&workspace(), "/w"), &Value::Null);
        let variables = vec![
            ("JIRA_TOKEN".to_string(), "s3cret".to_string()),
            ("JAVA_HOME".to_string(), "/jdk".to_string()),
        ];
        let passed = environment(&laid.config, &[], variables).unwrap();
        assert_eq!(
            passed.variables,
            vec![("JAVA_HOME".to_string(), "/jdk".to_string())]
        );
    }

    struct Lending;

    impl sdk::Provider for Lending {
        fn info(&self) -> sdk::Info {
            sdk::Info {
                id: "lending",
                name: "Lending",
                label: "Lending",
                access: sdk::Access::Key,
                rank: 1,
                window: 1,
                framing: sdk::Framing::Sse,
            }
        }

        fn settings(&self) -> &'static [sdk::Setting] {
            &[sdk::Setting {
                key: sdk::settings::TOKEN_VARIABLE,
                default: "LENT_TOKEN",
            }]
        }

        fn base(&self, _: &sdk::Ctx, _: &sdk::Config) -> String {
            String::new()
        }

        fn headers(&self, _: &sdk::Ctx, _: &sdk::Config) -> Vec<(String, String)> {
            Vec::new()
        }

        fn encode(&self, _: &sdk::Ctx, _: &sdk::EncodeInput) -> Result<sdk::Request, sdk::Refusal> {
            Err(sdk::Refusal::from("unused".to_string()))
        }

        fn frame(
            &self,
            _: &mut sdk::State,
            _: &[sdk::Frame],
            _: bool,
        ) -> Result<Vec<sdk::Event>, String> {
            Ok(Vec::new())
        }

        fn classify(&self, refused: &sdk::Refused) -> sdk::Refusal {
            sdk::Refusal::from(refused.body.to_string())
        }

        fn catalog(&self, _: &sdk::Ctx, _: &sdk::Config, _: &str) -> Option<sdk::Call> {
            None
        }

        fn page(&self, _: &sdk::Ctx, _: &sdk::Config, _: &Value) -> Result<sdk::Page, String> {
            Ok(sdk::Page::default())
        }
    }

    #[test]
    fn a_provider_s_token_variable_never_reaches_a_command_even_when_listed() {
        use super::lent;
        let user = json::parse(
            r#"{"environment":["LENT_*","MINE_TOKEN"],
            "settings":{"compatible":{"token_variable":"MINE_TOKEN"}}}"#,
        )
        .unwrap();
        let mut providers = builtin::ai_providers::registry::registry();
        providers.push(std::sync::Arc::new(Lending));
        let lent = lent(&providers, &[&user]);
        assert!(lent.contains(&"LENT_TOKEN".to_string()));
        let variables = [
            ("LENT_TOKEN", "s3cret"),
            ("LENT_TEAM", "payments"),
            ("MINE_TOKEN", "m1ne"),
        ];
        let variables = variables.map(|(name, value)| (name.to_string(), value.to_string()));
        let passed = environment(&user, &lent, variables.to_vec()).unwrap();
        assert_eq!(
            passed.variables,
            vec![("LENT_TEAM".to_string(), "payments".to_string())]
        );
    }
}
