use super::server::Server;

const OLD: &str = "# v0.1.0\n[ \"$*\" = 'daemon busy' ] || exit 1\necho 0\n";

fn runs(server: &Server) -> String {
    std::fs::read_to_string(server.root.join("bin/thing")).unwrap()
}

fn restarts(server: &Server) -> Vec<String> {
    let log = std::fs::read_to_string(server.root.join("log")).unwrap_or_default();
    let restarts = log.lines().filter(|line| line.starts_with("restart"));
    restarts.map(str::to_string).collect()
}

fn checking(server: &Server, said: &str) {
    let built = "thing-v0.2.0-x86_64-unknown-linux-musl";
    let body = format!(
        "# v0.2.0\ncase \"$*\" in 'daemon busy') echo 0 ;; 'daemon check') echo '{said}' ;; *) exit 1 ;; esac\n"
    );
    server.program(&format!("web/{built}/thing"), &body);
    let line = format!(
        "cd web && tar -czf {built}.tar.gz {built} && cksum <{built}.tar.gz | tr ' ' '-' >{built}.tar.gz.sha256"
    );
    let mut shell = std::process::Command::new("sh");
    server.ran(shell.args(["-c", &line]).current_dir(&server.root));
}

#[test]
fn a_release_whose_page_never_answers_gives_way_to_the_program_before_it() {
    let server = Server::open("dead", OLD);
    server.write("dead.v0.2.0", "");
    let done = server.tried(&[], &[]);
    assert!(!done.status.success());
    let said = String::from_utf8(done.stderr).unwrap();
    assert!(
        said.contains("earlier program is back and running"),
        "{said}"
    );
    assert!(runs(&server).contains("# v0.1.0"));
    assert_eq!(restarts(&server), ["restart v0.2.0", "restart v0.1.0"]);
}

#[test]
fn when_neither_answers_it_says_so_and_leaves_the_earlier_one() {
    let server = Server::open("both-dead", OLD);
    server.write("dead.v0.2.0", "");
    server.write("dead.v0.1.0", "");
    let done = server.tried(&[], &[]);
    let said = String::from_utf8(done.stderr).unwrap();
    assert!(said.contains("neither does the earlier one"), "{said}");
    assert!(runs(&server).contains("# v0.1.0"));
}

#[test]
fn a_release_that_says_it_is_wrong_is_undone_and_one_that_is_well_stays() {
    let server = Server::open("wrong", OLD);
    checking(&server, "wrong: the web page is off");
    assert!(!server.tried(&[], &[]).status.success());
    assert!(runs(&server).contains("# v0.1.0"));
    let server = Server::open("well", OLD);
    checking(&server, "ok");
    assert!(server.tried(&[], &[]).status.success());
    assert!(runs(&server).contains("# v0.2.0"));
    assert_eq!(restarts(&server), ["restart v0.2.0"]);
}

#[test]
fn a_release_that_does_not_know_the_check_is_judged_by_its_page() {
    let server = Server::open("unknowing", OLD);
    assert!(server.tried(&[], &[]).status.success());
    assert!(runs(&server).contains("# v0.2.0"));
}

#[test]
fn a_restart_that_is_refused_is_undone_too() {
    let server = Server::open("refused", OLD);
    server.write("unstartable.v0.2.0", "");
    let done = server.tried(&[], &[]);
    let said = String::from_utf8(done.stderr).unwrap();
    assert!(
        said.contains("earlier program is back and running"),
        "{said}"
    );
    assert!(runs(&server).contains("# v0.1.0"));
}

#[test]
fn an_update_killed_midway_is_tried_again_and_keeps_the_program_that_worked() {
    let server = Server::open("killed", OLD);
    server.program("bin/.thing.old", OLD);
    let built = "web/thing-v0.2.0-x86_64-unknown-linux-musl/thing";
    std::fs::copy(server.root.join(built), server.root.join("bin/thing")).unwrap();
    server.write("bin/.thing.trying", "");
    server.write("dead.v0.2.0", "");
    assert!(!server.tried(&[], &[]).status.success());
    assert!(runs(&server).contains("# v0.1.0"));
    std::fs::remove_file(server.root.join("dead.v0.2.0")).unwrap();
    assert!(server.tried(&[], &[]).status.success());
    assert!(runs(&server).contains("# v0.2.0"));
    assert!(!server.root.join("bin/.thing.trying").exists());
}

#[test]
fn an_undoing_killed_midway_still_has_a_program_to_go_back_to() {
    let server = Server::open("undone-midway", OLD);
    server.write("bin/.thing.trying", "");
    server.write("dead.v0.2.0", "");
    let done = server.tried(&[], &[]);
    let said = String::from_utf8(done.stderr).unwrap();
    assert!(
        said.contains("earlier program is back and running"),
        "{said}"
    );
    assert!(runs(&server).contains("# v0.1.0"));
}

#[test]
fn when_the_earlier_program_is_refused_too_it_never_says_it_runs() {
    let server = Server::open("refused-twice", OLD);
    server.write("unstartable.v0.2.0", "");
    server.write("unstartable.v0.1.0", "");
    let done = server.tried(&[], &[]);
    let said = String::from_utf8(done.stderr).unwrap();
    assert!(said.contains("neither does the earlier one"), "{said}");
}
