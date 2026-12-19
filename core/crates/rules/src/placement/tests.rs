use super::{holds_tests_inline, test_only};
use std::path::Path;

#[test]
fn a_test_module_written_inline_is_found_and_one_declared_apart_is_not() {
    assert!(holds_tests_inline(
        "fn a() {}\n#[cfg(test)]\nmod tests {\n}\n"
    ));
    assert!(holds_tests_inline(
        "#[cfg(test)]\npub(crate) mod testing {\n}\n"
    ));
    assert!(!holds_tests_inline("fn a() {}\n#[cfg(test)]\nmod tests;\n"));
    assert!(!holds_tests_inline("#[cfg(test)]\nfn helper() {}\n"));
}

#[test]
fn test_files_are_told_apart_from_the_code() {
    assert!(test_only(Path::new("src/store/foo/tests.rs")));
    assert!(test_only(Path::new("src/prompt/background_tests.rs")));
    assert!(test_only(Path::new("core/crates/testkit/src/rig.rs")));
    assert!(test_only(Path::new("crates/cli/tests/end_to_end/mock.rs")));
    assert!(!test_only(Path::new("src/store/foo.rs")));
}
