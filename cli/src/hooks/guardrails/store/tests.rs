use super::Store;
use json::Value;
use sdk::Attempt;
use testkit::Memory;

const ROOT: &str = "/home/ana";

fn home() -> String {
    format!("{ROOT}/{}", sys::brand::home())
}

fn judged(
    store: &Store,
    tool: &str,
    args: &str,
    paths: &[&str],
    read_only: bool,
) -> Result<(), String> {
    let args = json::parse(args).unwrap();
    let paths: Vec<String> = paths.iter().map(|path| (*path).to_string()).collect();
    let files = Memory::default();
    let attempt = Attempt {
        tool,
        args: &args,
        read_only,
        edits: !read_only,
        paths: &paths,
        root: ROOT,
        files: &files,
        skill: None,
    };
    store.check(&attempt, &[])
}

fn ran(store: &Store, command: &str) -> Result<(), String> {
    let args = Value::Object(vec![(
        "command".to_string(),
        Value::String(command.to_string()),
    )]);
    judged(store, "Bash", &args.to_json(), &[ROOT], false)
}

#[test]
fn a_file_tool_never_writes_the_program_s_sign_ins_people_or_records_when_the_root_holds_them() {
    let store = Store::new(&home(), ROOT);
    let name = sys::brand::home();
    for path in [
        format!("{name}/grants.json"),
        format!("{name}/people.json"),
        format!("{name}/remote/secret"),
        format!("{name}/accounts/abc/grants.json"),
        format!("{name}/agents/answers/task-1.json"),
        format!("~/{name}/sessions/x.jsonl"),
        format!("{}/grants.json", home()),
        home(),
    ] {
        let refused = judged(&store, "Write", "{}", &[&path], false);
        assert!(
            refused.is_err_and(|reason| reason.contains("settings, sign-ins")),
            "{path}"
        );
    }
}

#[test]
fn a_command_that_writes_into_the_program_home_is_refused() {
    let store = Store::new(&home(), ROOT);
    let name = sys::brand::home();
    for command in [
        format!("echo x > {name}/grants.json"),
        format!("cp evil ~/{name}/remote/secret"),
        format!("rm -rf $HOME/{name}/accounts"),
    ] {
        assert!(ran(&store, &command).is_err(), "{command}");
    }
    assert!(ran(&store, &format!("cat {name}/grants.json")).is_ok());
    assert!(ran(&store, "echo x > notes.md").is_ok());
}

#[test]
fn the_settings_the_configuration_guardrail_asks_about_are_left_to_it() {
    let store = Store::new(&home(), ROOT);
    let name = sys::brand::home();
    for path in [
        format!("{name}/config.json"),
        format!("{name}/plugins/p/plugin.toml"),
        format!("{name}/watches/w.json"),
    ] {
        assert!(
            judged(&store, "Write", "{}", &[&path], false).is_ok(),
            "{path}"
        );
    }
}

#[test]
fn a_program_home_chosen_elsewhere_is_held_whole_its_settings_included() {
    let store = Store::new("/srv/kept", ROOT);
    for path in ["/srv/kept/config.json", "/srv/kept/grants.json"] {
        assert!(
            judged(&store, "Write", "{}", &[path], false).is_err(),
            "{path}"
        );
    }
    assert!(judged(&store, "Write", "{}", &["/srv/kept-other/a"], false).is_ok());
}

#[test]
fn reading_and_the_rest_of_the_workspace_stay_free() {
    let store = Store::new(&home(), ROOT);
    let name = sys::brand::home();
    let grants = format!("{name}/grants.json");
    assert!(judged(&store, "Read", "{}", &[&grants], true).is_ok());
    assert!(judged(&store, "Write", "{}", &["src/main.rs"], false).is_ok());
    assert!(judged(&store, "Write", "{}", &[&format!("{name}x/a")], false).is_ok());
}
