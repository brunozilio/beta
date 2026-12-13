use super::*;
use crate::value::text;

#[test]
fn the_twenty_two_tools_are_declared_with_object_schemas_and_the_brand_filled() {
    let names: Vec<&str> = tools().iter().map(|tool| text(tool, "name")).collect();
    assert_eq!(
        names,
        [
            "browser_batch",
            "computer",
            "file_upload",
            "find",
            "form_input",
            "get_page_text",
            "javascript_tool",
            "list_connected_browsers",
            "navigate",
            "network_intercept",
            "read_console_messages",
            "read_network_requests",
            "read_page",
            "resize_window",
            "select_browser",
            "shortcuts_execute",
            "shortcuts_list",
            "switch_browser",
            "tabs_close_mcp",
            "tabs_context_mcp",
            "tabs_create_mcp",
            "upload_image",
        ]
    );
    for tool in tools() {
        let schema = schema(tool).to_json();
        assert_eq!(text(&schema, "type"), "object", "{}", text(tool, "name"));
        assert!(!tool.to_json().contains("{{"), "{}", text(tool, "name"));
    }
    assert!(known("navigate") && !known("nope"));
}
