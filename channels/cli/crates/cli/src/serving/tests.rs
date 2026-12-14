use super::asked;

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn serve_with_stdio_is_asked_for() {
    assert_eq!(asked(&args("serve --stdio")), Ok(true));
}

#[test]
fn serve_without_stdio_says_how_to_run_it() {
    let refused = asked(&args("serve")).unwrap_err();
    assert!(refused.contains("serve --stdio"), "{refused}");
}

#[test]
fn other_commands_are_left_alone() {
    assert_eq!(asked(&args("init")), Ok(false));
    assert_eq!(asked(&[]), Ok(false));
}
