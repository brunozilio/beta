use super::{Place, asked, run_one, told, write};
use json::Value;
use std::fs;
use testkit::ScriptedShell;

fn given(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

#[test]
fn a_check_of_the_folder_is_asked_with_the_flags_of_a_session() {
    let found = asked(&given("probe --trust-workspace")).unwrap().unwrap();
    assert!(found.trusting);
    assert_eq!(asked(&given("title")).unwrap(), None);
    assert!(asked(&given("probe --nothing x")).is_err());
}

#[test]
fn a_task_s_own_folder_takes_a_file_and_keeps_none_while_the_home_refuses_it() {
    let base = std::env::temp_dir().join(format!("probe-{}", std::process::id()));
    let task = base.join("home/board/tasks/task-1");
    fs::create_dir_all(&task).unwrap();
    let base = fs::canonicalize(&base).unwrap();
    let home = base.join("home").to_string_lossy().into_owned();
    let user = base.to_string_lossy().into_owned();
    let try_in = |root: &str| {
        let place = Place {
            home: &home,
            user: &user,
            root,
        };
        write(&place, &local::files::Files, &local::random::Random)
    };
    let own = format!("{home}/board/tasks/task-1");
    assert_eq!(try_in(&own), Ok(()));
    assert_eq!(fs::read_dir(&own).unwrap().count(), 0);
    let refused = try_in(&home).unwrap_err();
    assert!(refused.contains("keeps its own settings"), "{refused}");
    assert_eq!(fs::read_dir(&home).unwrap().count(), 1);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_command_that_cannot_run_says_why_and_each_answer_has_its_kind() {
    let shell = ScriptedShell::default();
    let failed = run_one("/work", &shell);
    let line = told(Ok(()), Err("no sandbox".to_string()));
    assert_eq!(line.get("write"), Some(&Value::Null));
    assert_eq!(line.get("run").and_then(Value::as_str), Some("no sandbox"));
    drop(failed);
}
