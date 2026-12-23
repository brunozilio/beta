use super::server::{KNOWS, Server};

fn count(log: &[String], wanted: &str) -> usize {
    log.iter().filter(|line| line.starts_with(wanted)).count()
}

#[test]
fn a_server_with_nothing_under_way_is_updated_at_once_and_only_once() {
    let server = Server::open("idle", KNOWS);
    let (said, log) = server.update(&[], &[]);
    assert_eq!(log, ["asked", "locked", "restart v0.2.0"]);
    assert!(said.ends_with("thing v0.2.0 is running.\n"), "{said}");
    let (_, again) = server.update(&[], &[]);
    assert_eq!(count(&again, "restart"), 0, "{again:?}");
}

#[test]
fn a_busy_server_is_waited_for_and_said_once_with_the_count_alone() {
    let server = Server::open("busy", KNOWS);
    server.write("busy", "2\n");
    server.write(
        "meanwhile",
        "[ \"$(grep -c sleep \"$ROOT/log\")\" -lt 3 ] || echo 0 >\"$ROOT/busy\"\n",
    );
    let (said, log) = server.update(&[], &[]);
    assert_eq!(count(&log, "sleep 15"), 3, "{log:?}");
    assert_eq!(said.matches("2 tasks under way").count(), 1, "{said}");
    assert!(said.contains("30 minutes") && said.contains("--now"));
    assert_eq!(log[log.len() - 3..], ["asked", "locked", "restart v0.2.0"]);
}

#[test]
fn a_server_too_loaded_to_answer_is_waited_for_as_a_busy_one() {
    let server = Server::open("unanswered", KNOWS);
    server.write("busy", "unknown\n");
    server.write(
        "meanwhile",
        "[ \"$(grep -c sleep \"$ROOT/log\")\" -lt 2 ] || echo 0 >\"$ROOT/busy\"\n",
    );
    let (said, log) = server.update(&[], &[]);
    assert_eq!(count(&log, "sleep 15"), 2, "{log:?}");
    assert!(
        said.contains("an unknown number of tasks under way"),
        "{said}"
    );
    assert_eq!(log[log.len() - 3..], ["asked", "locked", "restart v0.2.0"]);
}

#[test]
fn when_the_time_is_over_it_updates_anyway_and_says_so() {
    let server = Server::open("over", KNOWS);
    server.write("busy", "1\n");
    let (said, log) = server.update(&[], &[("UPDATE_WAIT", "60")]);
    assert_eq!(count(&log, "sleep"), 4, "{log:?}");
    assert!(said.contains("Updating with 1 task still under way."));
    assert_eq!(count(&log, "restart v0.2.0"), 1);
}

#[test]
fn a_person_in_a_hurry_does_not_wait() {
    let server = Server::open("now", KNOWS);
    server.write("busy", "4\n");
    let (said, log) = server.update(&["--now"], &[]);
    assert_eq!((count(&log, "sleep"), count(&log, "restart")), (0, 1));
    assert!(said.contains("4 tasks still under way"), "{said}");
}

#[test]
fn an_installed_version_that_does_not_know_the_question_is_updated_as_before() {
    let server = Server::open("older", "echo 'error: use status' >&2\nexit 1\n");
    let (_, log) = server.update(&[], &[]);
    assert_eq!(log, ["locked", "restart v0.2.0"]);
}

#[test]
fn a_release_published_while_it_waits_is_the_only_one_installed() {
    for (name, variables, wanted) in [
        ("newer", vec![], "v0.10.0"),
        (
            "asked-newer",
            vec![("VERSION", "v0.2.0"), ("UPDATE_NEWER", "yes")],
            "v0.10.0",
        ),
        ("pinned", vec![("VERSION", "v0.2.0")], "v0.2.0"),
    ] {
        let server = Server::open(name, KNOWS);
        server.release("v0.10.0");
        server.write("latest", "v0.2.0");
        server.write("busy", "1\n");
        server.write(
            "meanwhile",
            "echo 0 >\"$ROOT/busy\"\necho v0.10.0 >\"$ROOT/latest\"\n",
        );
        let (said, log) = server.update(&[], &variables);
        assert_eq!(count(&log, "restart"), 1, "{log:?}");
        assert_eq!(count(&log, &format!("restart {wanted}")), 1, "{log:?}");
        assert!(said.contains(&format!("{wanted} is running")), "{said}");
    }
}

#[test]
fn an_update_that_finds_another_one_did_the_work_restarts_nothing() {
    let server = Server::open("twice", KNOWS);
    server.write("busy", "1\n");
    server.write(
        "meanwhile",
        "echo 0 >\"$ROOT/busy\"\ncp \"$ROOT\"/web/thing-v0.2.0-x86_64-unknown-linux-musl/thing \"$ROOT/bin/thing\"\n",
    );
    let (_, log) = server.update(&[], &[]);
    assert_eq!((count(&log, "locked"), count(&log, "restart")), (1, 0));
}

#[test]
fn stopping_it_while_it_waits_changes_nothing() {
    let server = Server::open("stopped", KNOWS);
    server.write("busy", "1\n");
    server.write("meanwhile", "kill -INT $PPID\n");
    assert_eq!(server.tried(&[], &[]).status.code(), Some(130));
    let log = std::fs::read_to_string(server.root.join("log")).unwrap();
    assert_eq!(log, "asked\nsleep 15\n");
    let kept = std::fs::read_to_string(server.root.join("bin/thing")).unwrap();
    assert_eq!(kept, format!("#!/bin/sh\n{KNOWS}"));
}

#[test]
fn a_service_run_by_an_account_without_a_name_is_asked_all_the_same() {
    let server = Server::open("nameless", KNOWS);
    server.write("units/thing.service", "User=1001\n");
    let (_, log) = server.update(&[], &[]);
    assert_eq!(log, ["asked", "locked", "restart v0.2.0"]);
}
