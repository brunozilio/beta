use super::body;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::wires::testing::{
    assistant, call, result, shot, text, thought, turn, user,
};
use json::Value;
use sdk::{ToolSpec, Turn};

#[test]
fn the_whole_conversation_and_the_tools_are_asked_of_the_served_model() {
    let schema = json::parse(r#"{"type":"object","properties":{"file_path":{"type":"string"}}}"#)
        .unwrap_or(Value::Null);
    let sent = body(&Turn {
        model: "/models/qwen".to_string(),
        system: "You are the agent.".to_string(),
        max_tokens: 4096,
        messages: vec![
            user(vec![text("Read src/main.rs")]),
            assistant(vec![
                thought("hm", None, None),
                text("Reading."),
                call("call_0", "Read", r#"{"file_path":"a"}"#),
            ]),
            user(vec![result("call_0", "no such file", true)]),
        ],
        tools: vec![ToolSpec {
            name: "Read".to_string(),
            description: "Reads a file.".to_string(),
            schema,
        }],
        ..turn()
    });
    assert_eq!(sent.text("model"), "/models/qwen");
    assert_eq!(
        sent.at("stream_options").to_json(),
        r#"{"include_usage":true}"#
    );
    assert_eq!(sent.number("max_tokens"), Some(4096.0));
    assert_eq!(
        sent.at("messages").to_json(),
        concat!(
            r#"[{"role":"system","content":"You are the agent."},"#,
            r#"{"role":"user","content":"Read src/main.rs"},"#,
            r#"{"role":"assistant","content":"Reading.","tool_calls":[{"id":"call_0","type":"function","function":{"name":"Read","arguments":"{\"file_path\":\"a\"}"}}]},"#,
            r#"{"role":"tool","tool_call_id":"call_0","content":"Error: no such file"}]"#
        )
    );
    assert_eq!(
        sent.list("tools")[0]
            .at("function")
            .at("parameters")
            .at("properties")
            .at("file_path")
            .text("type"),
        "string"
    );
}

#[test]
fn a_prompt_joined_to_interrupted_results_goes_as_the_results_then_one_user_message() {
    let messages = vec![user(vec![result("t1", "interrupted", true), text("Go on")])];
    let sent = body(&Turn {
        system: String::new(),
        messages,
        ..turn()
    });
    assert_eq!(
        sent.at("messages").to_json(),
        r#"[{"role":"tool","tool_call_id":"t1","content":"Error: interrupted"},{"role":"user","content":"Go on"}]"#
    );
}

#[test]
fn an_image_in_a_tool_result_is_sent_visually() {
    let messages = vec![
        user(vec![text("inspect")]),
        assistant(vec![call("r", "Read", "{}")]),
        user(vec![shot("r", "shot")]),
    ];
    let sent = body(&Turn { messages, ..turn() });
    let visual = sent
        .list("messages")
        .iter()
        .find(|message| message.at("content").as_array().is_some())
        .map(|m| m.to_json());
    let expected = format!(
        "data:image/png;base64,{}",
        crate::ai_providers::wires::testing::PIXEL
    );
    assert!(visual.is_some_and(|found| found.contains(&expected)));
}
