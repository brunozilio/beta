use super::*;

#[test]
fn never_merges_and_never_promotes() {
    assert_eq!(Release.name(), "release");
    assert!(
        Release
            .instructions()
            .contains("never promote anything between environments")
    );
}
