use super::server::{KNOWS, SAYS, Server};

const PATH: &str = "units/thing-update.path";
const SERVICE: &str = "units/thing-update.service";

fn read(server: &Server, name: &str) -> String {
    std::fs::read_to_string(server.root.join(name)).unwrap_or_default()
}

#[test]
fn an_update_sets_up_the_unit_the_page_asks_through_once() {
    let server = Server::open("asker", KNOWS);
    server.update(&[], &[]);
    let root = server.root.to_string_lossy().into_owned();
    let desk = format!("{root}/thing-update");
    let path = read(&server, PATH);
    assert!(
        path.contains(&format!("PathChanged={desk}/ask\n")),
        "{path}"
    );
    let runs = format!("ExecStart={root}/bin/thing cloud update\n");
    let unit = read(&server, SERVICE);
    assert_eq!(unit.matches("Exec").count(), 1);
    assert!(unit.contains(&runs), "{unit}");
    for each in ["%", "$", "`", "EnvironmentFile", "User="] {
        assert!(!unit.contains(each) && !path.contains(each), "{each}");
    }
    assert_eq!(read(&server, "thing-update/ask"), "");
    assert_eq!(read(&server, "owner"), format!("someone {desk}/ask\n"));
    let wanted = [
        "stop thing-update.path",
        "enable thing-update.path",
        "restart thing-update.path",
    ];
    let asked = read(&server, "asker");
    assert_eq!(asked.lines().collect::<Vec<_>>(), wanted);
    server.write("asker", "");
    server.write("owner", "");
    server.program("stub/find", "echo \"$1\"\n");
    server.update(&[], &[]);
    assert_eq!(read(&server, "owner"), "", "touching the file asks again");
    let again = read(&server, "asker");
    assert_eq!(again, "is-active --quiet thing-update.path\n");
}

#[test]
fn a_machine_that_cannot_have_the_unit_is_updated_all_the_same() {
    let server = Server::open("asker-none", KNOWS);
    server.write("asker.no", "");
    let (said, log) = server.update(&[], &[]);
    assert!(said.ends_with("thing v0.2.0 is running.\n"), "{said}");
    assert!(log.contains(&"restart v0.2.0".to_string()));
}

#[test]
fn the_program_hears_that_the_update_waits_installs_and_ended() {
    let server = Server::open("told", SAYS);
    server.write("busy", "2\n");
    server.write("meanwhile", "echo 0 >\"$ROOT/busy\"\n");
    let (said, log) = server.update(&[], &[]);
    let wanted = [
        "waiting",
        "sleep 15",
        "waiting",
        "locked",
        "installing",
        "restart v0.2.0",
    ];
    assert_eq!(log, wanted);
    assert!(said.contains("2 tasks under way"), "{said}");
}

#[test]
fn whoever_does_not_wait_goes_on_and_whoever_cancels_stops_it() {
    let server = Server::open("told-now", SAYS);
    server.write("busy", "now\n");
    let (_, log) = server.update(&[], &[]);
    assert_eq!(log[..2], ["waiting", "locked"]);
    let server = Server::open("told-cancel", SAYS);
    server.write("busy", "cancelled\n");
    let done = server.tried(&[], &[]);
    assert_eq!(done.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&done.stderr).contains("cancelled this update"));
    assert_eq!(read(&server, "log"), "waiting\nfailed\n");
    let server = Server::open("told-late", SAYS);
    server.write("busy", "0\n");
    server.write("installing", "cancelled\n");
    assert_eq!(server.tried(&[], &[]).status.code(), Some(1));
    let log = read(&server, "log");
    assert_eq!(log, "waiting\nlocked\ninstalling\nfailed\n");
}

#[test]
fn a_failure_or_a_stop_lets_the_program_go_on() {
    let server = Server::open("told-failed", SAYS);
    server.write("latest", "nothing");
    assert_eq!(server.tried(&[], &[]).status.code(), Some(1));
    assert_eq!(read(&server, "log"), "failed\n");
    let server = Server::open("told-stopped", SAYS);
    server.write("busy", "1\n");
    server.write("meanwhile", "kill -INT $PPID\n");
    assert_eq!(server.tried(&[], &[]).status.code(), Some(130));
    assert_eq!(read(&server, "log"), "waiting\nsleep 15\nfailed\n");
}

#[test]
fn what_the_program_says_is_never_run_nor_repeated() {
    let server = Server::open("told-hostile", SAYS);
    server.write("busy", "$(touch \"$ROOT/owned\"); echo 1\n");
    server.write("installing", "`touch \"$ROOT/owned\"`\n");
    let (said, log) = server.update(&[], &[]);
    assert!(!said.contains("touch"), "{said}");
    assert!(!server.root.join("owned").exists());
    assert!(log.contains(&"restart v0.2.0".to_string()));
}
