use crate::ai_providers::jv::Jv;
use crate::ai_providers::wires::responses::{ORIGIN, body};
use crate::ai_providers::wires::testing::{
    assistant, call, result, shot, text, thought, turn, user,
};
use json::Value;
use sdk::{Block, ToolSpec, Turn};

fn read() -> ToolSpec {
    let schema = json::parse(r#"{"type":"object"}"#).unwrap_or(Value::Null);
    ToolSpec {
        name: "Read".to_string(),
        description: "Reads".to_string(),
        schema,
    }
}

#[test]
fn the_transcript_is_translated_into_items() {
    let sent = body(&Turn {
        model: "gpt-x".to_string(),
        system: "Be brief.".to_string(),
        effort: "max".to_string(),
        messages: vec![
            user(vec![text("Read a")]),
            assistant(vec![
                thought("plan", Some("enc"), Some(ORIGIN)),
                text("Reading."),
                call("c1", "Read", r#"{"file_path":"a"}"#),
            ]),
            user(vec![result("c1", "gone", true)]),
        ],
        tools: vec![read()],
        ..turn()
    });
    assert_eq!(sent.text("instructions"), "Be brief.");
    assert_eq!(sent.at("store"), &Value::Bool(false));
    assert_eq!(sent.at("reasoning").text("effort"), "high");
    assert_eq!(
        sent.list("tools")[0].at("parameters").text("type"),
        "object"
    );
    let input = sent.list("input");
    assert_eq!(
        input[0].to_json(),
        r#"{"type":"message","role":"user","content":[{"type":"input_text","text":"Read a"}]}"#
    );
    assert_eq!(input[1].text("encrypted_content"), "enc");
    assert_eq!(input[2].list("content")[0].text("type"), "output_text");
    assert_eq!(
        input[3].to_json(),
        r#"{"type":"function_call","call_id":"c1","name":"Read","arguments":"{\"file_path\":\"a\"}"}"#
    );
    assert_eq!(
        input[4].to_json(),
        r#"{"type":"function_call_output","call_id":"c1","output":"Error: gone"}"#
    );
    assert!(sent.get("max_output_tokens").is_none() && sent.get("prompt_cache_key").is_none());
}

#[test]
fn only_its_own_reasoning_and_searches_go_back() {
    let native = |origin: &str, item: &str| Block::Native {
        origin: origin.to_string(),
        item: json::parse(item).unwrap_or(Value::Null),
    };
    let call1 = r#"{"type":"web_search_call","id":"ws_1","status":"completed"}"#;
    let messages = vec![assistant(vec![
        native(ORIGIN, call1),
        native("Anthropic", r#"{"type":"x"}"#),
        text("Found it."),
    ])];
    let sent = body(&Turn { messages, ..turn() });
    assert_eq!(
        sent.at("input").to_json(),
        format!(
            r#"[{call1},{{"type":"message","role":"assistant","content":[{{"type":"output_text","text":"Found it."}}]}}]"#
        )
    );
    let reasoned = |payload: Option<&str>, origin: Option<&str>| {
        let messages = vec![
            user(vec![text("q")]),
            assistant(vec![
                thought("private", payload, origin),
                text("Visible answer"),
            ]),
            user(vec![text("go")]),
        ];
        body(&Turn { messages, ..turn() }).to_json()
    };
    assert!(reasoned(Some("OWN-ENCRYPTED"), Some(ORIGIN)).contains("OWN-ENCRYPTED"));
    assert!(!reasoned(Some("FOREIGN"), Some("other")).contains("FOREIGN"));
    assert!(!reasoned(Some("UNKNOWN"), None).contains("UNKNOWN"));
}

#[test]
fn an_image_in_a_tool_result_is_sent_visually() {
    let messages = vec![
        user(vec![text("inspect")]),
        assistant(vec![call("r", "Read", "{}")]),
        user(vec![shot("r", "shot")]),
    ];
    let sent = body(&Turn { messages, ..turn() });
    let output = sent
        .list("input")
        .iter()
        .find(|item| item.text("type") == "function_call_output")
        .map(|item| item.at("output").clone())
        .unwrap_or(Value::Null);
    assert_eq!(output.as_list()[1].text("type"), "input_image");
    assert_eq!(
        output.as_list()[1].text("image_url"),
        format!(
            "data:image/png;base64,{}",
            crate::ai_providers::wires::testing::PIXEL
        )
    );
}

fn found(names: &[&str]) -> String {
    let tools: Vec<String> = names
        .iter()
        .map(|name| format!(r#"{{"name":"{name}","description":"","parameters":{{}}}}"#))
        .collect();
    format!("Loaded; call them from now on:\n[{}]", tools.join(","))
}

fn spec(name: &str) -> ToolSpec {
    ToolSpec {
        name: name.to_string(),
        description: format!("{name} does it"),
        schema: json::parse(r#"{"type":"object"}"#).unwrap_or(Value::Null),
    }
}

#[test]
fn a_tool_a_search_loaded_joins_the_conversation_where_it_was_loaded_and_leaves_the_tools_list() {
    let info = "mcp__jira__atlassianUserInfo";
    let sent = body(&Turn {
        model: "gpt-5.6-sol".to_string(),
        messages: vec![
            user(vec![text("who am I")]),
            assistant(vec![
                call("s1", "ToolSearch", r#"{"query":"x"}"#),
                call("s2", "ToolSearch", r#"{"query":"y"}"#),
                call("r1", "Read", "{}"),
            ]),
            user(vec![
                result("s1", &found(&[info, "mcp__other__gone"]), false),
                result("s2", &found(&[info]), false),
                result("r1", &found(&["Read"]), false),
            ]),
        ],
        tools: vec![spec("Read"), spec("ToolSearch"), spec(info)],
        ..turn()
    });
    let names: Vec<&str> = sent
        .list("tools")
        .iter()
        .map(|tool| tool.text("name"))
        .collect();
    assert_eq!(names, vec!["Read", "ToolSearch"]);
    let input = sent.list("input");
    let at = input.iter().position(|item| {
        item.text("call_id") == "s1" && item.text("type") == "function_call_output"
    });
    let added = format!(
        r#"{{"type":"additional_tools","role":"developer","tools":[{{"type":"function","name":"{info}","description":"{info} does it","parameters":{{"type":"object"}},"strict":false}}]}}"#
    );
    assert_eq!(at.map(|at| input[at + 1].to_json()), Some(added));
    assert_eq!(
        input
            .iter()
            .filter(|item| item.text("type") == "additional_tools")
            .count(),
        1
    );
}

#[test]
fn a_tool_whose_search_failed_stays_declared() {
    let messages = vec![
        user(vec![text("go")]),
        assistant(vec![call("s1", "ToolSearch", "{}")]),
        user(vec![result("s1", &found(&["mcp__a__b"]), true)]),
    ];
    let sent = body(&Turn {
        messages,
        tools: vec![spec("ToolSearch"), spec("mcp__a__b")],
        ..turn()
    });
    assert_eq!(sent.list("tools").len(), 2);
    assert!(!sent.at("input").to_json().contains("additional_tools"));
}
