use super::*;

#[test]
fn kills_or_explains_every_surviving_mutant_on_the_changed_lines_only() {
    assert_eq!(Mutation.name(), "mutation");
    let said = Mutation.instructions();
    assert!(said.contains("git diff --unified=0"));
    assert!(said.contains("Never change what the pull request carries"));
    assert!(said.contains("A frozen acceptance test is never changed"));
    assert!(said.contains("without a test or a reason"));
    assert!(said.find("write or strengthen a unit test") < said.find("is equivalent"));
}
