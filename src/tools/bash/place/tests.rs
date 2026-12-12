use super::*;

#[test]
fn the_folder_a_command_ends_in_is_read_off_its_output() {
    let (printed, folder) = split("hi\n\n\u{1e}cwd=/work/app\n");
    assert_eq!(printed, "hi\n");
    assert_eq!(folder.as_deref(), Some("/work/app"));
    assert_eq!(split("no mark"), ("no mark".to_string(), None));
    assert!(wrapped("make").starts_with("make\n__status=$?"));
}

#[test]
fn a_leading_cd_names_where_the_command_runs() {
    let at = |command: &str| entered("/work/app", command);
    assert_eq!(at("ls"), "/work/app");
    assert_eq!(at("cd sub && make"), "/work/app/sub");
    assert_eq!(at("cd '/tmp/x'; ls"), "/tmp/x");
    assert_eq!(at("cd .. && ls"), "/work");
    assert_eq!(at("cd ../.. && ls"), "/");
    assert_eq!(target("cd ~ && ls"), None);
    assert_eq!(target("cd app/x && make"), Some("app/x"));
}
