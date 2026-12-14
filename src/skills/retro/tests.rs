use super::*;

#[test]
fn keeps_only_what_repeated_prefers_a_machine_check_and_never_ranks_people() {
    let said = Retro.instructions();
    assert!(said.contains("at least twice"));
    assert!(said.contains("Calibrate the scales") && said.contains("Per DD6 depth"));
    assert!(said.find("Calibrate the scales") < said.find("Group what went wrong"));
    assert!(said.find("a test, a linter rule") < said.find("a line in `AGENTS.md`"));
    assert!(said.contains("baseline") && said.contains("never per person"));
    assert!(said.contains("Never merge"));
    assert!(
        said.contains("cost per accepted change")
            && said.contains(&toolbox::brand::fill("{name}.task.id"))
    );
}
