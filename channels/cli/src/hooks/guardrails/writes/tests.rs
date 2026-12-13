use super::writes;

#[test]
fn a_command_that_can_change_a_file_is_told_from_one_that_reads() {
    for changes in [
        "echo x > a",
        "sed -i s/a/b/ a",
        "rm a",
        "git checkout -- a",
        "cp b a",
    ] {
        assert!(writes(changes), "{changes}");
    }
    for reads in [
        "cat a",
        "grep x a 2>&1",
        "git diff a",
        "shasum -a 256 a >/dev/null",
    ] {
        assert!(!writes(reads), "{reads}");
    }
}
