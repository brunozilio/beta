use super::super::bash::Bash;
use super::{ONLY_READ, Placed, explained};
use crate::modes::Contained;
use sdk::{Tool, ToolCtx};
use testkit::{Rig, args};

fn bash() -> Bash {
    let trees = ["/work/api".to_string()];
    Bash::placed(&Placed::new(&trees, Contained::default()))
}

fn rig() -> Rig {
    Rig::new()
        .with_file("/work/api/src/a.rs", "x")
        .with_file("/work/api/lib/b.rs", "x")
}

fn starts(command: &str, bash: &Bash, rig: &Rig) -> String {
    let input = args(&format!(r#"{{"command":"{command}"}}"#));
    let _ = bash.run(&rig.ctx(), &input);
    let calls = rig.shell.calls.lock().unwrap();
    calls.last().unwrap().1.clone()
}

fn ended(folder: &str) -> Result<sdk::ports::Output, String> {
    Ok(sdk::ports::Output {
        status: 0,
        text: format!("\n\u{1e}cwd={folder}\n"),
    })
}

#[test]
fn commands_of_a_task_with_one_repository_start_inside_it() {
    let (bash, rig) = (bash(), rig());
    assert_eq!(starts("ls", &bash, &rig), "/work/api");
    let make = args(r#"{"command":"make"}"#);
    assert_eq!(bash.paths_in(&rig.ctx(), &make), ["/work/api"]);
    let several = ["/work/api".to_string(), "/work/web".to_string()];
    let several = Bash::placed(&Placed::new(&several, Contained::default()));
    assert_eq!(starts("ls", &several, &rig), "/work");
}

#[test]
fn a_folder_already_entered_can_be_entered_again() {
    let rig = rig().shell_says(ended("/work/api/src"));
    let bash = bash();
    assert_eq!(starts("cd api && ls", &bash, &rig), "/work");
    assert_eq!(starts("cd api && ls", &bash, &rig), "/work");
    assert_eq!(starts("cd lib; ls", &bash, &rig), "/work/api");
    let input = args(r#"{"command":"cd lib && ls"}"#);
    let judged = bash.paths_in(&rig.ctx(), &input);
    assert_eq!(judged[0], "/work/api/lib");
    assert_eq!(starts("cd lib || mkdir lib", &bash, &rig), "/work/api/src");
    assert_eq!(starts("cd nowhere && ls", &bash, &rig), "/work/api/src");
}

#[test]
fn a_workspace_inside_tmp_is_entered_again_like_any_other() {
    let rig = Rig::new()
        .with_file("/tmp/work/api/lib/b.rs", "x")
        .shell_says(ended("/tmp/work/api"))
        .shell_says(ended("/tmp/work/gone"));
    let ctx = ToolCtx {
        root: "/tmp/work",
        ..rig.ctx()
    };
    let bash = Bash::default();
    for (command, start) in [
        ("cd api && ls", "/tmp/work"),
        ("cd api && ls", "/tmp/work"),
        ("ls", "/tmp/work"),
    ] {
        let input = args(&format!(r#"{{"command":"{command}"}}"#));
        let _ = bash.run(&ctx, &input);
        let calls = rig.shell.calls.lock().unwrap();
        assert_eq!(calls.last().unwrap().1, start, "{command}");
    }
}

#[test]
fn a_write_the_plan_does_not_allow_yet_is_explained() {
    let said = || "touch: a: Read-only file system".to_string();
    assert!(explained(said(), true).ends_with(ONLY_READ));
    assert_eq!(explained(said(), false), said());
}
