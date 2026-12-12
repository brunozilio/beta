use super::*;

#[test]
fn asks_for_evidence_for_every_criterion() {
    assert_eq!(Implement.name(), "implement");
    assert!(
        Implement
            .instructions()
            .contains("No criterion is done without the command you ran")
    );
}

#[test]
fn hands_mechanical_steps_to_the_implementer_and_checks_its_work() {
    let text = Implement.instructions();
    assert!(text.contains("to the implementer agent with a brief"));
    assert!(text.contains("Never take its report on trust"));
    assert!(text.contains("is not yours to change"));
    assert!(text.contains(".plan.md"));
    assert!(text.find("Load the mutation skill") < text.find("Load the run-and-check skill"));
}

#[test]
fn raises_the_cirk_score_with_the_persons_approval_and_never_lowers_it() {
    let text = Implement.instructions();
    assert!(text.contains("propose the new line and the policy it gives"));
    assert!(text.contains("go on under the new policy"));
    assert!(text.contains("A score is never lowered mid-task"));
}
