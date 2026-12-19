use super::masked;

#[test]
fn a_check_piped_into_a_filter_is_found() {
    for command in [
        "cargo test 2>&1 | tail -20",
        "make check | grep error",
        "cd app && npm test | head",
    ] {
        assert!(masked(command), "{command}");
    }
}

#[test]
fn pipes_that_hide_no_check_are_left_alone() {
    for command in [
        "grep -rn foo src | head",
        "git log | head",
        "cargo test",
        "set -o pipefail; npm test | tail",
        "make check || echo failed",
        "npm run build | node report.js",
    ] {
        assert!(!masked(command), "{command}");
    }
}
