use super::*;

#[test]
fn explains_the_conventional_commit_format() {
    assert_eq!(Commit.name(), "commit");
    assert!(Commit.instructions().contains("type(scope): summary"));
}
