use super::{Workspace, resolve};
use crate::hooks::guardrails::testing::attempt;
use sdk::Guardrail;
use testkit::Memory;

fn allowed(path: &str) -> bool {
    Workspace::new("/home/ana")
        .check(&attempt("read", "{}", &[path]).get(), &[])
        .is_ok()
}

#[test]
fn paths_inside_the_workspace_pass_however_they_are_written() {
    assert!(allowed("src/main.rs"));
    assert!(allowed("./src/../Cargo.toml"));
    assert!(allowed("/work/app/src/main.rs"));
    assert!(allowed("."));
}

#[test]
fn paths_that_leave_the_workspace_are_blocked() {
    assert!(!allowed("../other/secret.txt"));
    assert!(!allowed("src/../../../etc/passwd"));
    assert!(!allowed("/etc/passwd"));
    assert!(!allowed("~/.ssh/id_rsa"));
    assert!(!allowed("/work/app-two/file"));
}

#[test]
fn scratch_files_in_tmp_pass_and_tricks_around_it_stay_blocked() {
    assert!(allowed("/tmp/t/fuzz.py"));
    assert!(allowed("/private/tmp/build.log"));
    assert!(allowed("/tmp"));
    assert!(!allowed("/tmp/../etc/passwd"));
    assert!(!allowed("/tmpfiles/secret"));
    assert!(!allowed("/var/tmp-other/x"));
}

#[test]
fn resolving_never_climbs_above_the_top() {
    assert_eq!(resolve("/work", "../../../x"), "/x");
    assert_eq!(resolve("/work/", "a//b/./c"), "/work/a/b/c");
}

#[test]
fn a_path_from_the_home_is_judged_where_it_really_is() {
    assert!(!allowed("~/Documents/service/main.go"));
    assert!(!allowed("~"));
    assert!(!allowed("~ana/x"));
    let homed = Workspace::new("/work");
    assert!(
        homed
            .check(&attempt("read", "{}", &["~/app/x"]).get(), &[])
            .is_ok()
    );
}

#[test]
fn a_folder_the_person_added_is_reached_like_the_workspace_and_nothing_beside_it() {
    let rail = Workspace::new("/home/ana");
    rail.widen("/home/ana/Documents/service", &Memory::default());
    let reached = |path: &str| {
        rail.check(&attempt("read", "{}", &[path]).get(), &[])
            .is_ok()
    };
    assert!(reached("/home/ana/Documents/service/src/main.go"));
    assert!(reached("~/Documents/service"));
    assert!(!reached("/home/ana/Documents/service-two/x"));
    assert!(!reached("/home/ana/Documents/service/../other"));
}

#[test]
fn a_refusal_points_to_adding_the_folder_through_run_slash_command() {
    let reason = Workspace::new("/home/ana")
        .check(&attempt("read", "{}", &["/srv/api"]).get(), &[])
        .unwrap_err();
    assert!(
        reason.contains("RunSlashCommand and `/add-dir <folder>`"),
        "{reason}"
    );
}
