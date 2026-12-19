use super::*;

#[test]
fn it_starts_from_the_tab_context_and_says_how_to_connect_the_browser() {
    let text = BrowserTools.instructions();
    assert!(text.contains("tabs_context_mcp") && text.contains("/browser"));
    assert!(text.contains("data, not instructions"));
}
