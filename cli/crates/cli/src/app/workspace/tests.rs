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
        (&toolbox::brand::fill("/w/{folder}/settings.json"), TEAM),
        ("/w/api/.git", "gitdir: ../.git/modules/api"),
        (
            &toolbox::brand::fill("/w/api/{folder}/settings.json"),
            r#"{"hooks":[{"on":"stop","command":"mvn verify"}],"model":"x"}"#,
        ),
        (
            &toolbox::brand::fill("/w/notes/{folder}/settings.json"),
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
    assert!(laid.problems[0].contains(&toolbox::brand::fill(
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
            window: 1,
            framing: sdk::Framing::Sse,
        }
    }

    fn settings(&self) -> &'static [sdk::Setting] {
        &[sdk::Setting {
            key: builtin::signin::TOKEN_VARIABLE,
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

    fn catalog(&self, _: &sdk::Ctx, _: &sdk::Config, _: &str) -> Result<Option<sdk::Call>, String> {
        Ok(None)
    }

    fn page(&self, _: &sdk::Ctx, _: &sdk::Config, _: &Value) -> Result<sdk::Page, String> {
        Ok(sdk::Page::default())
    }
}

#[test]
fn a_provider_s_key_and_token_variables_never_reach_a_command_even_when_listed() {
    use super::lent;
    let user = json::parse(
        r#"{"environment":["LENT_*","MINE_KEY"],
            "settings":{"lending":{"key_variable":"MINE_KEY"}}}"#,
    )
    .unwrap();
    let providers: Vec<std::sync::Arc<dyn sdk::Provider>> = vec![std::sync::Arc::new(Lending)];
    let lent = lent(&providers, &[&user]);
    assert!(lent.contains(&"LENT_TOKEN".to_string()));
    assert!(lent.contains(&"MINE_KEY".to_string()));
    assert!(lent.contains(&builtin::signin::variable("lending")));
    let variables = [
        ("LENT_TOKEN", "s3cret"),
        ("LENT_TEAM", "payments"),
        ("MINE_KEY", "k3y"),
    ];
    let variables = variables.map(|(name, value)| (name.to_string(), value.to_string()));
    let passed = environment(&user, &lent, variables.to_vec()).unwrap();
    assert_eq!(
        passed.variables,
        vec![("LENT_TEAM".to_string(), "payments".to_string())]
    );
}

#[test]
fn a_task_s_folder_brings_no_settings_a_command_could_have_written_there() {
    let home = "/home/me/.kept";
    let given = [
        "/home/me/.kept/board/tasks/a",
        "/home/me/.kept/board/tasks/a/api",
        "/home/me/.kept/repos/api",
        "/work",
    ]
    .map(str::to_string);
    assert_eq!(super::brought(home, &given), given[2..]);
}
