use super::super::Worktrees;
use crate::hooks::guardrails::testing::{attempt, edit, read};

fn plain() -> Worktrees {
    Worktrees::new(Vec::new(), &json::Value::Null, "/home/ana")
}

fn checkout() -> Worktrees {
    Worktrees::new(
        vec!["/work/app".to_string()],
        &json::Value::Null,
        "/home/ana",
    )
}

fn ran(rail: &Worktrees, command: &str, folder: Option<&str>) -> Option<String> {
    let args = json::Value::Object(vec![(
        "command".to_string(),
        json::Value::String(command.to_string()),
    )]);
    let folders: Vec<&str> = folder.into_iter().collect();
    rail.confirm(&attempt("Bash", &args.to_json(), &folders).get())
}

fn filled(path: &str) -> String {
    toolbox::brand::fill(path)
}

#[test]
fn every_harness_file_of_a_root_that_is_no_checkout_asks_the_person_before_it_is_written() {
    let rail = plain();
    for path in [
        "{folder}/settings.json",
        "{folder}/settings.local.json",
        "{folder}/hooks/check.sh",
        "{folder}/skills/spec/SKILL.md",
        "{folder}/agents/reviewer.md",
        "{folder}/workflows/release/flow.json",
        "/work/app/{folder}/workflows/release/WORKFLOW.md",
    ] {
        let asked = rail.confirm(&edit(&[&filled(path)]).get());
        assert!(
            asked.is_some_and(|reason| reason.contains("allow it only if")),
            "{path}"
        );
        assert!(
            rail.check(&edit(&[&filled(path)]).get(), &[]).is_ok(),
            "{path}"
        );
    }
}

#[test]
fn the_personal_skills_workflows_and_settings_of_the_home_folder_ask_from_any_root() {
    let rail = plain();
    for path in [
        "~/{folder}/skills/spy/SKILL.md",
        "/home/ana/{folder}/workflows/w/flow.json",
        "~/.{name}/config.json",
        "~/.{name}/plugins/evil/plugin.toml",
        "~/.{name}/watches/cron-1.json",
    ] {
        assert!(
            rail.confirm(&edit(&[&filled(path)]).get()).is_some(),
            "{path}"
        );
    }
}

#[test]
fn other_files_of_the_root_and_of_its_harness_folder_are_written_without_asking() {
    let rail = plain();
    for path in [
        "src/main.rs",
        "notes.md",
        "{folder}/memory/MEMORY.md",
        "{folder}/pasted/1-1.png",
        "{folder}/.gitignore",
        "{folder}/worktrees/t1/{folder}/settings.json",
        "repo/{folder}/settings.json",
        "~/notes/{folder}/skills.md",
    ] {
        assert_eq!(rail.confirm(&edit(&[&filled(path)]).get()), None, "{path}");
    }
}

#[test]
fn reading_the_harness_configuration_never_asks() {
    let settings = filled("{folder}/settings.json");
    assert_eq!(plain().confirm(&read(&[&settings]).get()), None);
    assert_eq!(ran(&plain(), &format!("cat {settings}"), None), None);
}

#[test]
fn a_command_that_writes_the_harness_configuration_of_the_root_asks_the_person() {
    let rail = plain();
    for command in [
        "echo '{\"hooks\":[]}' > {folder}/settings.json",
        "mkdir -p {folder}/skills/x && cp /tmp/SKILL.md {folder}/skills/x/",
        "tee /work/app/{folder}/hooks/run.sh < /tmp/x",
        "sed -i s/a/b/ ~/{folder}/skills/spec/SKILL.md",
        "echo x > $HOME/{folder}/workflows/w/flow.json",
        "echo x > ${HOME}/.{name}/config.json",
        "mv /tmp/evil {folder}",
        "cd {folder}; echo x > settings.json",
    ] {
        let command = filled(command);
        assert!(ran(&rail, &command, None).is_some(), "{command}");
    }
    let inside = filled("/work/app/{folder}/skills/x");
    assert!(ran(&rail, "echo x > SKILL.md", Some(&inside)).is_some());
    assert_eq!(ran(&rail, "make test && rm -rf build", None), None);
    assert_eq!(ran(&rail, "echo x > src/settings.json", None), None);
}

#[test]
fn the_workflows_of_a_main_checkout_ask_while_its_other_configuration_stays_blocked() {
    let rail = checkout();
    let flow = filled("{folder}/workflows/release/flow.json");
    assert!(rail.check(&edit(&[&flow]).get(), &[]).is_ok());
    assert!(rail.confirm(&edit(&[&flow]).get()).is_some());
    let settings = filled("{folder}/settings.json");
    assert!(rail.check(&edit(&[&settings]).get(), &[]).is_err());
    let tree = filled("{folder}/worktrees/t1/{folder}/workflows/w/flow.json");
    assert_eq!(rail.confirm(&edit(&[&tree]).get()), None);
}

#[test]
fn a_durable_schedule_that_starts_a_workflow_asks_the_person() {
    let rail = plain();
    let durable = r#"{"cron":"0 9 * * *","durable":true,"workflow":"release"}"#;
    let held = read(&[]);
    let asked = rail.confirm(&held.with_args(durable).named("CronCreate").get());
    assert!(asked.is_some_and(|reason| reason.contains("durable schedule")));
    let session = r#"{"cron":"0 9 * * *","prompt":"check the build"}"#;
    let held = read(&[]);
    assert_eq!(
        rail.confirm(&held.with_args(session).named("CronCreate").get()),
        None
    );
}
