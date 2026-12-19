use super::{Asked, asked, program};

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn no_argument_or_stdio_serves_sessions_runs_serves_runs_and_version_says_the_version() {
    assert_eq!(asked(&args("")), Ok(Asked::Sessions));
    assert_eq!(asked(&args("--stdio")), Ok(Asked::Sessions));
    assert_eq!(asked(&args("--runs")), Ok(Asked::Runs));
    assert_eq!(asked(&args("--runs --stdio")), Ok(Asked::Runs));
    assert_eq!(asked(&args("--stdio --runs")), Ok(Asked::Runs));
    assert_eq!(asked(&args("--version")), Ok(Asked::Version));
}

#[test]
fn anything_else_says_how_to_run_it() {
    for line in [
        "serve --stdio",
        "--runs --runs",
        "--stdio --stdio",
        "--version --stdio",
        "--runs --version",
    ] {
        let refused = asked(&args(line)).unwrap_err();
        assert!(
            refused.contains(&format!("{} --stdio", program()))
                && refused.contains(&format!("{} --runs", program())),
            "{refused}"
        );
    }
}

#[test]
fn the_program_is_named_after_the_brand() {
    assert_eq!(program(), format!("{}-engine", sys::brand::name()));
}
