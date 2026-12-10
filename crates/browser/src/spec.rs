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

const DECLARED: &str = r###"[
  {
    "name": "browser_batch",
    "description": "Run several browser tool calls in one round trip, in order, stopping at the first error. Use it whenever you can predict two or more steps (click a field, type, press Enter, screenshot). The user approves the batch once unless every item only reads. Coordinates refer to the screenshot taken before the batch. Cannot be nested.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "actions": {
          "type": "array",
          "minItems": 1,
          "description": "Calls to run in order, e.g. [{\"name\":\"computer\",\"input\":{\"action\":\"left_click\",\"ref\":\"ref_3\",\"tabId\":1,\"action_summary\":\"Opens the inbox\"}},{\"name\":\"get_page_text\",\"input\":{\"tabId\":1}}]",
          "items": {
            "type": "object",
            "properties": {
              "name": {
                "type": "string",
                "description": "Browser tool name."
              },
              "input": {
                "type": "object",
                "description": "That tool's input, with an explicit tabId and the same action_summary it needs when called directly."
              }
            },
            "required": [
              "name",
              "input"
            ]
          }
        }
      },
      "required": [
        "actions"
      ]
    }
  },
  {
    "name": "computer",
    "description": "Mouse, keyboard and screenshots in a tab. Prefer a ref from read_page or find over coordinates; take coordinates from the latest screenshot and click the centre of the element.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "action": {
          "type": "string",
          "enum": [
            "left_click",
            "right_click",
            "type",
            "screenshot",
            "wait",
            "scroll",
            "key",
            "left_click_drag",
            "double_click",
            "triple_click",
            "zoom",
            "scroll_to",
            "hover"
          ],
          "description": "left_click, right_click, double_click, triple_click: click at coordinate or ref. type: type text. key: press keys in text. scroll: scroll at coordinate. scroll_to: bring ref into view. left_click_drag: drag from start_coordinate to coordinate. hover: move to coordinate or ref. screenshot: capture the tab. zoom: capture region. wait: wait duration seconds."
        },
        "action_summary": {
          "type": "string",
          "description": "Required on clicks, drags, key and type: a few words on the effect, e.g. 'Opens the Filters menu'. No reasons, no secrets."
        },
        "coordinate": {
          "type": "array",
          "items": {
            "type": "number"
          },
          "minItems": 2,
          "maxItems": 2,
          "description": "[x, y] in screenshot pixels. End point for left_click_drag."
        },
        "duration": {
          "type": "number",
          "minimum": 0,
          "maximum": 10,
          "description": "Seconds to wait, at most 10."
        },
        "modifiers": {
          "type": "string",
          "description": "Keys held while clicking: ctrl, shift, alt, cmd, win; combine with \"+\"."
        },
        "ref": {
          "type": "string",
          "description": "Element ref from read_page or find (ref_1). Alternative to coordinate; required for scroll_to."
        },
        "region": {
          "type": "array",
          "items": {
            "type": "number"
          },
          "minItems": 4,
          "maxItems": 4,
          "description": "[x0, y0, x1, y1] to capture for zoom."
        },
        "repeat": {
          "type": "number",
          "minimum": 1,
          "maximum": 100,
          "description": "Times to repeat key, 1 to 100."
        },
        "save_to_disk": {
          "type": "boolean",
          "description": "screenshot or zoom: save the image and return its path, to share it with the user."
        },
        "scale": {
          "type": "number",
          "minimum": 0.1,
          "maximum": 1,
          "description": "screenshot or zoom: image scale in [0.1, 1]; coordinates stay in the full-size frame."
        },
        "scroll_amount": {
          "type": "number",
          "minimum": 1,
          "maximum": 10,
          "description": "Wheel ticks, default 3."
        },
        "scroll_direction": {
          "type": "string",
          "enum": [
            "up",
            "down",
            "left",
            "right"
          ],
          "description": "Required for scroll."
        },
        "start_coordinate": {
          "type": "array",
          "items": {
            "type": "number"
          },
          "minItems": 2,
          "maxItems": 2,
          "description": "[x, y] start of left_click_drag."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        },
        "text": {
          "type": "string",
          "description": "Text to type, or space-separated keys for key (\"Backspace Enter\", \"cmd+a\")."
        }
      },
      "required": [
        "action",
        "tabId"
      ]
    }
  },
  {
    "name": "file_upload",
    "description": "Put workspace files into a file input by ref. Never click a file input: it opens a picker you cannot see. Under 10 MB per call.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "paths": {
          "type": "array",
          "items": {
            "type": "string"
          },
          "description": "Absolute paths inside the workspace or saved by the browser tools."
        },
        "ref": {
          "type": "string",
          "description": "Ref of the file input from read_page or find."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        }
      },
      "required": [
        "paths",
        "ref",
        "tabId"
      ]
    }
  },
  {
    "name": "find",
    "description": "Find up to 20 elements from a description (\"search bar\", \"login button\") and return their refs.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "query": {
          "type": "string",
          "description": "What to find."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        }
      },
      "required": [
        "query",
        "tabId"
      ]
    }
  },
  {
    "name": "form_input",
    "description": "Set a form field by ref: checkbox, select, text or number.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "action_summary": {
          "type": "string",
          "description": "A few words on the effect, e.g. 'Sets the date to 29 September'. No reasons, no secrets."
        },
        "ref": {
          "type": "string",
          "description": "Field ref from read_page or find."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        },
        "value": {
          "type": [
            "string",
            "boolean",
            "number"
          ],
          "description": "Boolean for checkboxes, option value or text for selects, otherwise text or number."
        }
      },
      "required": [
        "ref",
        "value",
        "tabId"
      ]
    }
  },
  {
    "name": "get_page_text",
    "description": "Plain text of the page, main content first. Best for reading.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        }
      },
      "required": [
        "tabId"
      ]
    }
  },
  {
    "name": "javascript_tool",
    "description": "Run JavaScript in the page and return the last expression's value or the error.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "action": {
          "type": "string",
          "description": "Always 'javascript_exec'."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        },
        "text": {
          "type": "string",
          "description": "Code. Top-level await works; the last expression is returned, so do not use return."
        },
        "frame": {
          "type": "object",
          "description": "Run in a frame instead, chosen by origin and/or urlPrefix. The frame must be on an approved site.",
          "properties": {
            "origin": {
              "type": "string"
            },
            "urlPrefix": {
              "type": "string"
            }
          }
        }
      },
      "required": [
        "action",
        "text",
        "tabId"
      ]
    }
  },
  {
    "name": "list_connected_browsers",
    "description": "List connected Chrome browsers: deviceId, name, platform, isLocal, inUse. Needed only when a tool says several are connected and none is selected, or the user wants to change; then ask the user and call select_browser. Never pick one yourself.",
    "inputSchema": {
      "type": "object",
      "properties": {},
      "required": []
    }
  },
  {
    "name": "navigate",
    "description": "Open a URL, or url \"back\"/\"forward\" in history. Without tabId (outside browser_batch) a tab of this session's group is used or created and the tab list is appended. Close tabs you opened before finishing.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group. Required for back/forward and inside browser_batch."
        },
        "url": {
          "type": "string",
          "description": "URL (https:// assumed), or \"back\" or \"forward\"."
        }
      },
      "required": [
        "url"
      ]
    }
  },
  {
    "name": "network_intercept",
    "description": "Change a tab's HTTP traffic: rewrite a request, answer it without the network, block it, or rewrite the real response. Rules last until removed, times runs out or the tab leaves the site. Add before the requests happen, check list for hits, clear when done.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "action": {
          "type": "string",
          "enum": [
            "add",
            "list",
            "remove",
            "clear"
          ],
          "description": "add, list, remove (by ruleId) or clear."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        },
        "urlPattern": {
          "type": "string",
          "description": "add: wildcard over the full URL (* any text, ? one char), e.g. *://api.example.com/v1/*."
        },
        "stage": {
          "type": "string",
          "enum": [
            "request",
            "response"
          ],
          "description": "add: request (default) or response."
        },
        "method": {
          "type": "string",
          "description": "add: only this HTTP method."
        },
        "resourceType": {
          "type": "string",
          "description": "add: only this type (Document, XHR, Fetch, Script, Image...)."
        },
        "request": {
          "type": "object",
          "description": "Stage request: change the request and send it.",
          "properties": {
            "url": {
              "type": "string"
            },
            "method": {
              "type": "string"
            },
            "headers": {
              "type": "object",
              "description": "Name to value; null removes."
            },
            "body": {
              "type": "string",
              "description": "New body."
            }
          }
        },
        "respond": {
          "type": "object",
          "description": "Stage request: answer with this response instead of the network.",
          "properties": {
            "status": {
              "type": "number",
              "description": "Default 200."
            },
            "headers": {
              "type": "object",
              "description": "Name to value; null removes."
            },
            "body": {
              "type": "string",
              "description": "Body; set a matching Content-Type."
            }
          }
        },
        "block": {
          "description": "Stage request: true, or an error name such as Failed, TimedOut, AccessDenied."
        },
        "response": {
          "type": "object",
          "description": "Stage response: change the real response.",
          "properties": {
            "status": {
              "type": "number"
            },
            "headers": {
              "type": "object",
              "description": "Name to value; null removes."
            },
            "body": {
              "type": "string",
              "description": "Replaces the body."
            },
            "replace": {
              "type": "array",
              "description": "Replacements applied in order, after body.",
              "items": {
                "type": "object",
                "properties": {
                  "find": {
                    "type": "string"
                  },
                  "with": {
                    "type": "string"
                  },
                  "regex": {
                    "type": "boolean",
                    "description": "find is a regex; with may use $1."
                  }
                },
                "required": [
                  "find"
                ]
              }
            }
          }
        },
        "times": {
          "type": "number",
          "description": "add: remove after this many uses; 0 keeps it."
        },
        "ruleId": {
          "type": "string",
          "description": "remove: the rule ID."
        }
      },
      "required": [
        "action",
        "tabId"
      ]
    }
  },
  {
    "name": "read_console_messages",
    "description": "Console messages of a tab's current site. Always pass a pattern.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "clear": {
          "type": "boolean",
          "description": "Clear after reading."
        },
        "limit": {
          "type": "number",
          "description": "Most messages, default 100."
        },
        "onlyErrors": {
          "type": "boolean",
          "description": "Errors and exceptions only."
        },
        "pattern": {
          "type": "string",
          "description": "Regex filter, e.g. 'error|warning'."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        }
      },
      "required": [
        "tabId"
      ]
    }
  },
  {
    "name": "read_network_requests",
    "description": "HTTP requests of a tab's current page, cleared when it moves to another site.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "clear": {
          "type": "boolean",
          "description": "Clear after reading."
        },
        "limit": {
          "type": "number",
          "description": "Most requests, default 100."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        },
        "urlPattern": {
          "type": "string",
          "description": "Keep URLs containing this text, e.g. '/api/'."
        }
      },
      "required": [
        "tabId"
      ]
    }
  },
  {
    "name": "read_page",
    "description": "Accessibility tree of the page with refs (ref_12) for computer, form_input and find. Capped at max_chars; narrow with filter, depth or ref_id.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "depth": {
          "type": "number",
          "description": "Tree depth, default 15."
        },
        "filter": {
          "type": "string",
          "enum": [
            "interactive",
            "all"
          ],
          "description": "\"interactive\" for controls only; default all."
        },
        "max_chars": {
          "type": "number",
          "description": "Output cap, default 50000."
        },
        "ref_id": {
          "type": "string",
          "description": "Read only this element and its children."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        }
      },
      "required": [
        "tabId"
      ]
    }
  },
  {
    "name": "resize_window",
    "description": "Resize the tab's window.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "height": {
          "type": "number",
          "description": "Pixels."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        },
        "width": {
          "type": "number",
          "description": "Pixels."
        }
      },
      "required": [
        "width",
        "height",
        "tabId"
      ]
    }
  },
  {
    "name": "select_browser",
    "description": "Use the browser with this deviceId, chosen by the user from list_connected_browsers.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "deviceId": {
          "type": "string",
          "description": "From list_connected_browsers."
        }
      },
      "required": [
        "deviceId"
      ]
    }
  },
  {
    "name": "shortcuts_execute",
    "description": "Run a shortcut the user saved in the extension: returns its instructions and opens its start URL; then carry them out.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "shortcutId": {
          "type": "string",
          "description": "Id or command name from shortcuts_list."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        }
      },
      "required": [
        "shortcutId",
        "tabId"
      ]
    }
  },
  {
    "name": "shortcuts_list",
    "description": "List the user's saved browser shortcuts.",
    "inputSchema": {
      "type": "object",
      "properties": {},
      "required": []
    }
  },
  {
    "name": "switch_browser",
    "description": "Ask every connected Chrome to show a Connect button and wait up to 2 minutes for the user to pick one. Use when the user wants to choose inside Chrome.",
    "inputSchema": {
      "type": "object",
      "properties": {},
      "required": []
    }
  },
  {
    "name": "tabs_close_mcp",
    "description": "Close a tab of this session's group.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "tabId": {
          "type": "integer",
          "description": "Tab ID from this session's group."
        }
      },
      "required": [
        "tabId"
      ]
    }
  },
  {
    "name": "tabs_context_mcp",
    "description": "List the tabs of this session's group. Call it before other browser tools, then open your own tab with tabs_create_mcp unless the user wants one of theirs.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "createIfEmpty": {
          "type": "boolean",
          "description": "Create the group, in a new window with an empty tab, when there is none."
        }
      },
      "required": []
    }
  },
  {
    "name": "tabs_create_mcp",
    "description": "Open a new empty tab in this session's group. Close it with tabs_close_mcp when done, unless the user wants it open.",
    "inputSchema": {
      "type": "object",
      "properties": {},
      "required": []
    }
  },
  {
    "name": "upload_image",
    "description": "Upload a recent screenshot (by imageId) to a file input by ref or drop it at a coordinate. IDs expire after a few minutes; for files use file_upload.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "coordinate": {
          "type": "array",
          "items": {
            "type": "number"
          },
          "description": "[x, y] drop target; or ref, not both."
        },
        "filename": {
          "type": "string",
          "description": "Default image.png."
        },
        "imageId": {
          "type": "string",
          "description": "ID of a screenshot taken just before."
        },
        "ref": {
          "type": "string",
          "description": "File input ref; or coordinate, not both."
        },
        "tabId": {
          "type": "number",
          "description": "Tab ID from this session's group."
        }
      },
      "required": [
        "imageId",
        "tabId"
      ]
    }
  }
]"###;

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
