use super::*;
use crate::testing::Folder;
use ports::Shell as _;

#[test]
fn what_a_command_prints_is_told_before_it_ends() {
    let folder = Folder::new("shell-watch");
    let told = Mutex::new(Vec::new());
    let printed = |text: &str| told.lock().unwrap().push(text.to_string());
    let watch = Watch {
        stop: &|| false,
        printed: &printed,
    };
    let out = Shell::default()
        .run_watched(
            "echo one; sleep 1; echo $WATCHED",
            &folder.text(),
            10_000,
            &[("WATCHED", "yes")],
            &watch,
        )
        .unwrap();
    assert_eq!(out.text, "one\nyes\n");
    let told = told.lock().unwrap();
    assert!(told.iter().any(|text| text == "one\n"), "{told:?}");
}

#[test]
fn a_command_stops_when_asked_and_keeps_what_it_printed() {
    let folder = Folder::new("shell-stop");
    let started = Instant::now();
    let stop = || started.elapsed() > Duration::from_millis(300);
    let watch = Watch {
        stop: &stop,
        printed: &|_| {},
    };
    let out = Shell::default()
        .run_watched(
            "echo started; sleep 30",
            &folder.text(),
            60_000,
            &[],
            &watch,
        )
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(out.status, STOPPED);
    assert_eq!(out.text, "started\n");
}

#[test]
fn output_combines_stdout_and_stderr_in_the_given_folder() {
    let folder = Folder::new("shell-output");
    let out = Shell::default()
        .run("pwd; echo out; echo err >&2", &folder.text(), 5000)
        .unwrap();
    assert_eq!(out.status, 0);
    assert!(out.text.contains("out\nerr\n"));
    let shown = out.text.lines().next().unwrap_or("");
    assert!(shown.ends_with(folder.text().rsplit('/').next().unwrap_or("?")));
}

#[test]
fn a_variable_reaches_the_command_as_given_without_being_quoted_into_it() {
    let folder = Folder::new("shell-env");
    let given = [("DEMO_HOOK_EVENT", "/tmp/it's here.json")];
    let out = Shell::default()
        .run_with(
            "printf %s \"$DEMO_HOOK_EVENT\"",
            &folder.text(),
            5000,
            &given,
        )
        .unwrap();
    assert_eq!(out.text, "/tmp/it's here.json");
}

#[test]
fn a_command_gets_only_the_environment_it_was_given() {
    let folder = Folder::new("shell-cleared");
    let given = vec![("DEMO_KEPT".to_string(), "yes".to_string())];
    let shell = Shell::new(given);
    let line = "printf '%s/%s' \"$DEMO_KEPT\" \"${HOME:-none}\"";
    let out = shell.run(line, &folder.text(), 5000).unwrap();
    assert_eq!(out.text, "yes/none");
    let id = shell.start(line, &folder.text()).unwrap();
    assert_eq!(settled(&shell, &id).text, "yes/none");
}

#[test]
fn a_background_command_can_be_handed_variables_outside_its_command_line() {
    let folder = Folder::new("shell-start-env");
    let shell = Shell::default();
    let given = [("DEMO_SECRET", "it's kept")];
    let line = "printf %s \"$DEMO_SECRET\"";
    let id = shell.start_with(line, &folder.text(), &given).unwrap();
    assert_eq!(settled(&shell, &id).text, "it's kept");
    assert!(!shell.jobs()[0].command.contains("kept"));
}

#[test]
fn the_exit_status_is_returned_not_turned_into_an_error() {
    let folder = Folder::new("shell-status");
    assert_eq!(
        Shell::default()
            .run("exit 3", &folder.text(), 5000)
            .unwrap()
            .status,
        3
    );
}

#[test]
fn a_command_with_quotes_is_run_as_given() {
    let folder = Folder::new("shell-quotes");
    let out = Shell::default()
        .run("echo \"a 'b' $((1+2))\"", &folder.text(), 5000)
        .unwrap();
    assert_eq!(out.text, "a 'b' 3\n");
}

#[test]
fn a_slow_command_is_killed_with_its_children_and_the_error_says_when() {
    let folder = Folder::new("shell-timeout");
    let started = Instant::now();
    let error = Shell::default()
        .run("sleep 30 & sleep 30", &folder.text(), 300)
        .unwrap_err();
    assert!(error.contains("timed out after 300 ms"));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_timed_out_command_still_shows_what_it_printed() {
    let folder = Folder::new("shell-timeout-printed");
    let error = Shell::default()
        .run("echo started; sleep 30", &folder.text(), 300)
        .unwrap_err();
    assert!(error.contains("timed out after 300 ms"));
    assert!(error.ends_with("it printed this before:\nstarted\n"));
}

#[test]
fn a_missing_folder_or_empty_command_is_refused() {
    let folder = Folder::new("shell-bad");
    assert!(
        Shell::default()
            .run("echo x", &folder.join("nope"), 1000)
            .is_err()
    );
    assert!(Shell::default().run("  ", &folder.text(), 1000).is_err());
}

fn settled(shell: &Shell, id: &str) -> sdk::ports::Progress {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut text = String::new();
    loop {
        let progress = shell.read(id).unwrap();
        text.push_str(&progress.text);
        if progress.exit.is_some() || Instant::now() > deadline {
            let rest = shell.read(id).unwrap().text;
            text.push_str(&rest);
            return sdk::ports::Progress {
                text,
                exit: progress.exit,
            };
        }
        thread::sleep(POLL);
    }
}

#[test]
fn a_background_command_runs_without_waiting_and_reports_its_exit() {
    let folder = Folder::new("shell-background");
    let shell = Shell::default();
    let started = Instant::now();
    let id = shell
        .start("echo ready; sleep 0.2; exit 4", &folder.text())
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(id, "bg_1");
    let done = settled(&shell, &id);
    assert!(done.text.contains("ready"));
    assert_eq!(done.exit, Some(4));
    assert_eq!(shell.read(&id).unwrap().text, "");
    assert!(shell.log(&id).unwrap().contains("ready"));
    assert_eq!(shell.jobs()[0].command, "echo ready; sleep 0.2; exit 4");
}

#[test]
fn a_background_command_is_stopped_with_its_children() {
    let folder = Folder::new("shell-stop");
    let shell = Shell::default();
    let id = shell.start("sleep 30 & sleep 30", &folder.text()).unwrap();
    assert_eq!(shell.jobs()[0].exit, None);
    let started = Instant::now();
    assert!(shell.stop(&id).unwrap().exit.is_some());
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(shell.jobs()[0].exit.is_some());
}

#[test]
fn a_background_command_seen_to_end_takes_the_children_it_left_with_it() {
    let folder = Folder::new("shell-orphans");
    let shell = Shell::default();
    let id = shell
        .start("sleep 30 & echo $! > left; exit 0", &folder.text())
        .unwrap();
    assert_eq!(settled(&shell, &id).exit, Some(0));
    let left = std::fs::read_to_string(folder.join("left")).unwrap();
    let alive = || {
        std::process::Command::new("kill")
            .args(["-0", left.trim()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    };
    assert!(!alive());
    assert_eq!(shell.stop(&id).unwrap().exit, Some(0));
}

#[test]
fn an_unknown_job_or_a_bad_start_says_what_to_do() {
    let folder = Folder::new("shell-unknown");
    let shell = Shell::default();
    assert!(
        shell
            .read("bg_9")
            .unwrap_err()
            .contains("run_in_background")
    );
    assert!(shell.stop("bg_9").is_err());
    assert!(shell.log("bg_9").is_err());
    assert!(shell.start(" ", &folder.text()).is_err());
    assert!(shell.start("true", &folder.join("nope")).is_err());
    assert!(shell.jobs().is_empty());
}
