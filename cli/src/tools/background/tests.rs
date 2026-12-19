use super::*;
use testkit::{Rig, args};

fn progress(text: &str, exit: Option<i32>) -> Result<Progress, String> {
    Ok(Progress {
        text: text.into(),
        exit,
    })
}

#[test]
fn the_output_says_whether_the_task_still_runs_without_waiting() {
    let rig = Rig::new();
    rig.shell.progresses(progress("listening on 3000\n", None));
    rig.shell.progresses(progress("", Some(2)));
    let input = args(r#"{"task_id":"bg_1","block":false}"#);
    let first = TaskOutput.run(&rig.ctx(), &input).unwrap();
    assert_eq!(first, "running\nlistening on 3000\n");
    let second = TaskOutput.run(&rig.ctx(), &input).unwrap();
    assert_eq!(second, "exited with status 2\n(no new output)");
    assert!(TaskOutput.read_only());
    assert_eq!(rig.shell.asked.lock().unwrap()[0], ("bg_1".into(), false));
}

#[test]
fn blocking_waits_until_the_task_ends_and_gathers_what_it_printed() {
    let rig = Rig::new();
    rig.shell.progresses(progress("building\n", None));
    rig.shell.progresses(progress("done\n", Some(0)));
    let out = TaskOutput
        .run(&rig.ctx(), &args(r#"{"task_id":"bg_1","timeout":5000}"#))
        .unwrap();
    assert_eq!(out, "exited with status 0\nbuilding\ndone\n");
}

#[test]
fn stop_ends_the_task_and_takes_the_old_shell_id_too() {
    let rig = Rig::new();
    rig.shell.progresses(progress("bye\n", Some(-1)));
    rig.shell.progresses(progress("", Some(-1)));
    let out = TaskStop
        .run(&rig.ctx(), &args(r#"{"task_id":"bg_1"}"#))
        .unwrap();
    assert_eq!(out, "stopped\nbye\n");
    assert!(
        TaskStop
            .run(&rig.ctx(), &args(r#"{"shell_id":"bg_2"}"#))
            .is_ok()
    );
    assert_eq!(rig.shell.asked.lock().unwrap()[1], ("bg_2".into(), true));
    let missing = TaskStop.run(&rig.ctx(), &args("{}")).unwrap_err();
    assert!(missing.contains("task_id"));
    assert!(!TaskStop.read_only());
}
