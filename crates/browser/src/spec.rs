use std::sync::OnceLock;

use json::Value;
use json::schema::Schema;

pub fn tools() -> &'static [Value] {
    static TOOLS: OnceLock<Vec<Value>> = OnceLock::new();
    TOOLS.get_or_init(|| {
        let text = DECLARED.replace("{{NAME}}", &sys::brand::title());
        json::parse(&text)
            .ok()
            .and_then(|value| value.as_array().map(<[Value]>::to_vec))
            .unwrap_or_default()
    })
}

pub fn known(name: &str) -> bool {
    tools()
        .iter()
        .any(|tool| crate::value::text(tool, "name") == name)
}

pub fn schema(tool: &Value) -> Schema {
    let declared = tool.get("inputSchema").cloned().unwrap_or(Value::Null);
    Schema::Declared(Box::new(declared))
}

const DECLARED: &str = include_str!("../spec/tools.json");

#[cfg(test)]
mod tests {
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
}
