use super::*;

#[test]
fn changes_no_code_and_no_spec() {
    assert_eq!(CrossSpecs.name(), "cross-specs");
    assert!(
        CrossSpecs
            .instructions()
            .contains("Change no code and no spec")
    );
}
