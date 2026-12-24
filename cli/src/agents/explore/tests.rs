use super::*;
use crate::agents::searching;

#[test]
fn searches_with_the_tools_of_a_reader_and_bash_kept_to_reading() {
    assert!(!Explore.read_only());
    assert_eq!(Explore.tools(), Some(searching::TOOLS.to_vec()));
    assert!(Explore.instructions().contains(reading_bash!()));
    assert!(Explore.instructions().contains("git log, blame, diff"));
}

#[test]
fn runs_on_the_explore_model_with_the_small_effort_and_asks_for_the_breadth() {
    assert_eq!(Explore.model(), Some("explore"));
    assert_eq!(Explore.effort(), None);
    assert!(Explore.description().contains("very thorough"));
    assert!(Explore.description().contains("takes several searches"));
    assert!(Explore.description().contains("not when one Grep"));
}
