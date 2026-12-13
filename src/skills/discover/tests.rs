use super::*;

#[test]
fn scores_six_dimensions_and_maps_the_sum_to_a_depth() {
    assert_eq!(Discover.name(), "discover");
    let said = Discover.instructions();
    assert!(said.contains("DD6: I<n> D<n> S<n> T<n> P<n> B<n> = <sum>, <depth>"));
    for depth in [
        "Skip, 6 to 8",
        "Focused, 9 to 11",
        "Structured, 12 to 14",
        "Iterative, 15 or more",
    ] {
        assert!(said.contains(depth), "{depth}");
    }
    assert!(said.contains("A sum of 6 to 8 that does not meet the Skip conditions is Focused"));
}

#[test]
fn stabilizes_an_incident_first_and_rescores_after_each_session() {
    let said = Discover.instructions();
    assert!(said.contains("load the incident skill instead"));
    assert!(said.contains("score DD6 again"));
    assert!(said.contains("never answer for someone absent"));
    assert!(said.contains("Discovered: yes"));
    assert!(said.find("score DD6 again") < said.find("ExitPlanMode"));
}
