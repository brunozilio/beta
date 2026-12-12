use super::*;
use crate::tools;

#[test]
fn is_read_only_with_only_the_search_tools() {
    assert!(Explore.read_only());
    assert_eq!(
        Explore.tools(),
        Some(vec!["Read", "Glob", "Grep", "RepoMap", "ServiceMap", "LSP"])
    );
}

#[test]
fn runs_on_the_explore_tier_with_the_small_effort_and_asks_for_the_breadth() {
    assert_eq!(Explore.tier(), Some("explore"));
    assert_eq!(Explore.effort(), None);
    assert!(Explore.description().contains("very thorough"));
}

#[test]
fn every_tool_it_lists_exists_and_is_read_only() {
    let all = tools::with_configured();
    for name in TOOLS {
        let tool = all.iter().find(|tool| tool.name() == *name);
        assert!(tool.is_some_and(|tool| tool.read_only()), "{name}");
    }
}
