use super::*;

#[test]
fn leaves_the_approval_to_the_qa() {
    assert_eq!(Validate.name(), "validate");
    assert!(
        Validate
            .instructions()
            .contains("You do not approve the release")
    );
}
