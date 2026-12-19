use super::StopSlop;
use sdk::Skill;

#[test]
fn keeps_facts_out_of_the_cuts() {
    let instructions = StopSlop.instructions();
    assert_eq!(StopSlop.name(), "stop-slop");
    assert!(instructions.contains("do not drop a number, a caveat"));
}
