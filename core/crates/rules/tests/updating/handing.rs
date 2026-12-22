use super::server::{KNOWS, Server};

const MARKED: &str = "echo \"ruled $* ${VERSION:-} ${UPDATE_WAIT:-}\" >>\"$ROOT/log\"\nexit 7\n";

fn older(name: &str) -> Server {
    let server = Server::open(name, KNOWS);
    server.write("own", "v0.1.9");
    server
}

#[test]
fn an_older_copy_hands_over_to_the_script_of_the_release_with_the_same_words() {
    let server = older("hands");
    server.write("web/v0.2.0.sh", MARKED);
    let done = server.tried(&["--now"], &[("UPDATE_WAIT", "60")]);
    assert_eq!(done.status.code(), Some(7), "{done:?}");
    let log = std::fs::read_to_string(server.root.join("log")).unwrap();
    assert_eq!(log, "handed\nruled update --now v0.2.0 60\n");
}

#[test]
fn it_hands_over_once_and_the_release_waits_and_installs() {
    let server = older("once");
    server.write("busy", "1\n");
    server.write("meanwhile", "echo 0 >\"$ROOT/busy\"\n");
    let (said, log) = server.update(&[], &[]);
    let wanted = [
        "handed",
        "asked",
        "sleep 15",
        "asked",
        "locked",
        "restart v0.2.0",
    ];
    assert_eq!(log, wanted);
    assert_eq!(said.matches("Downloading").count(), 1, "{said}");
    server.write("web/v0.2.0.sh", &server.script("v0.1.9"));
    let (_, again) = server.update(&[], &[]);
    assert_eq!(again, ["handed"]);
}

#[test]
fn a_release_older_than_the_copy_is_installed_by_the_rules_of_the_copy() {
    let server = Server::open("back", KNOWS);
    server.write("own", "v0.10.0");
    server.write("web/v0.2.0.sh", MARKED);
    let (_, log) = server.update(&[], &[("VERSION", "v0.2.0")]);
    assert_eq!(log, ["asked", "locked", "restart v0.2.0"]);
}

#[test]
fn a_release_that_came_out_during_the_wait_takes_over_with_the_time_that_is_left() {
    let server = Server::open("left", KNOWS);
    server.release("v0.3.0");
    server.write("web/v0.3.0.sh", MARKED);
    server.write("latest", "v0.2.0");
    server.write("busy", "1\n");
    server.write(
        "meanwhile",
        "echo 0 >\"$ROOT/busy\"\necho v0.3.0 >\"$ROOT/latest\"\n",
    );
    let done = server.tried(&[], &[("UPDATE_WAIT", "60")]);
    assert_eq!(done.status.code(), Some(7), "{done:?}");
    let log = std::fs::read_to_string(server.root.join("log")).unwrap();
    assert!(log.ends_with("handed\nruled update v0.3.0 45\n"), "{log}");
}

#[test]
fn a_script_that_cannot_be_fetched_changes_nothing() {
    let server = older("gone");
    std::fs::remove_file(server.root.join("web/v0.2.0.sh")).unwrap();
    assert!(!server.tried(&[], &[]).status.success());
    let kept = std::fs::read_to_string(server.root.join("bin/thing")).unwrap();
    assert_eq!(kept, format!("#!/bin/sh\n{KNOWS}"));
}

#[test]
fn stopping_an_update_that_was_handed_over_changes_nothing() {
    let server = older("cut");
    server.write("busy", "1\n");
    server.write("meanwhile", "kill -INT $PPID\n");
    assert_eq!(server.tried(&[], &[]).status.code(), Some(130));
    let kept = std::fs::read_to_string(server.root.join("bin/thing")).unwrap();
    assert_eq!(kept, format!("#!/bin/sh\n{KNOWS}"));
}

#[test]
fn another_copy_of_another_version_is_named_once_and_never_touched() {
    let server = Server::open("copy", KNOWS);
    std::fs::create_dir_all(server.root.join(".local/bin")).unwrap();
    server.program(".local/bin/thing", "echo old\n");
    let copy = server.root.join(".local/bin/thing");
    let copy = copy.display();
    let (said, _) = server.update(&[], &[]);
    assert_eq!(said.matches(&format!("{copy} update")).count(), 1, "{said}");
    let kept = std::fs::read_to_string(server.root.join(".local/bin/thing")).unwrap();
    assert_eq!(kept, "#!/bin/sh\necho old\n");
    std::fs::remove_file(server.root.join(".local/bin/thing")).unwrap();
    std::os::unix::fs::symlink(
        server.root.join("bin/thing"),
        server.root.join(".local/bin/thing"),
    )
    .unwrap();
    let (said, _) = server.update(&[], &[]);
    assert!(!said.contains("Another"), "{said}");
}
