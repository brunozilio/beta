use super::*;

#[test]
fn hands_the_reviewers_only_the_spec_and_the_diff() {
    assert_eq!(Review.name(), "review");
    let said = Review.instructions();
    assert!(said.contains("nothing else"));
    assert!(said.find("frozen acceptance tests are untouched") < said.find("Start the reviewers"));
    assert!(said.contains("Autonomous, quality_reviewer alone"));
    assert!(said.find("mutation.md") < said.find("Start the reviewers"));
}
