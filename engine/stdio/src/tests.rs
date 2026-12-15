use super::{Asked, asked, program};

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn no_argument_or_stdio_serves_and_version_says_the_version() {
    assert_eq!(asked(&args("")), Ok(Asked::Serve));
    assert_eq!(asked(&args("--stdio")), Ok(Asked::Serve));
    assert_eq!(asked(&args("--version")), Ok(Asked::Version));
}

#[test]
fn anything_else_says_how_to_run_it() {
    let refused = asked(&args("serve --stdio")).unwrap_err();
    assert!(
        refused.contains(&format!("{} --stdio", program())),
        "{refused}"
    );
}

#[test]
fn the_program_is_named_after_the_brand() {
    assert_eq!(program(), format!("{}-engine", sys::brand::name()));
}
