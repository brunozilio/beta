use super::*;

#[test]
fn the_folder_a_command_ends_in_is_read_off_its_output() {
    let (printed, folder) = split("hi\n\n\u{1e}cwd=/work/app\n");
    assert_eq!(printed, "hi\n");
    assert_eq!(folder.as_deref(), Some("/work/app"));
    assert_eq!(split("no mark"), ("no mark".to_string(), None));
    assert!(wrapped("make", false).starts_with("make\n__status=$?"));
}

#[test]
fn a_folder_the_command_removed_prints_no_error_and_no_folder() {
    assert!(wrapped("make", false).contains("$(pwd -P 2>/dev/null)"));
    assert_eq!(split("done\n\n\u{1e}cwd=\n").1, None);
}

#[test]
fn a_leading_cd_names_where_the_command_runs() {
    let at = |command: &str| entered("/work/app", command);
    assert_eq!(at("ls"), "/work/app");
    assert_eq!(at("cd sub && make"), "/work/app/sub");
    assert_eq!(at("cd '/tmp/x'; ls"), "/tmp/x");
    assert_eq!(at("cd .. && ls"), "/work");
    assert_eq!(at("cd ../.. && ls"), "/");
    assert_eq!(target("cd app/x && make"), Some("app/x"));
    assert_eq!(target("cdk deploy"), None);
    assert_eq!(target("cd - && ls"), None);
}

#[test]
fn a_cd_to_the_home_is_named_as_written_so_the_guardrails_judge_it() {
    let at = |command: &str| entered("/work/app", command);
    assert_eq!(at("cd ~/Documents/service && ls"), "~/Documents/service");
    assert_eq!(at("cd ~ && ls"), "~");
    assert_eq!(at("cd && ls"), "~");
    assert_eq!(at("cd $HOME/x && ls"), "/work/app");
}

#[test]
fn a_check_piped_into_a_filter_keeps_its_status_or_says_the_shell_cannot() {
    let piped = wrapped("cargo test | tail", true);
    assert!(piped.starts_with("if (set -o pipefail) 2>/dev/null; then set -o pipefail;"));
    assert!(piped.contains("-ne 141"));
    assert!(!wrapped("ls", false).contains("set -o pipefail"));
    assert!(unpiped("x\n\n\u{1e}cwd=/w\n\u{1e}nopipefail\n"));
    assert!(!unpiped("x\n\n\u{1e}cwd=/w\n"));
    assert!(!unpiped("\u{1e}nopipefail\n"));
}
