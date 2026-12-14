use super::body;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::wires::testing::{
    assistant, call, read_tool, result, text, thought, turn, user,
};
use sdk::{Block, Image, Turn};

fn asked(messages: Vec<sdk::Message>) -> Turn {
    Turn {
        model: "claude-haiku-4.5".to_string(),
        system: "Be terse.".to_string(),
        messages,
        tools: vec![read_tool()],
        ..turn()
    }
}

#[test]
fn a_first_turn_opens_with_the_system_prompt_and_offers_the_tools() {
    let sent = body(&asked(vec![user(vec![text("What is in a.txt?")])]));
    let state = sent.at("conversationState");
    let current = state.at("currentMessage").at("userInputMessage");
    assert_eq!(current.text("content"), "Be terse.\n\nWhat is in a.txt?");
    assert_eq!(
        (current.text("modelId"), state.text("chatTriggerType")),
        ("claude-haiku-4.5", "MANUAL")
    );
    assert!(state.get("history").is_none());
    let tool = &current.at("userInputMessageContext").list("tools")[0];
    assert_eq!(
        tool.at("toolSpecification")
            .at("inputSchema")
            .at("json")
            .text("type"),
        "object"
    );
}

#[test]
fn tool_calls_go_to_the_history_and_their_results_to_the_current_message() {
    let sent = body(&asked(vec![
        user(vec![text("Read a")]),
        assistant(vec![
            thought("plan", None, None),
            text("Reading."),
            call("t1", "Read", r#"{"file_path":"a"}"#),
        ]),
        user(vec![result("t1", "pineapple", true)]),
    ]));
    let state = sent.at("conversationState");
    let history = state.list("history");
    assert_eq!(
        history[0].at("userInputMessage").text("content"),
        "Be terse.\n\nRead a"
    );
    assert_eq!(
        history[1].at("assistantResponseMessage").to_json(),
        r#"{"content":"Reading.","toolUses":[{"toolUseId":"t1","name":"Read","input":{"file_path":"a"}}]}"#
    );
    let current = state.at("currentMessage").at("userInputMessage");
    assert_eq!(current.text("content"), "");
    assert_eq!(
        current
            .at("userInputMessageContext")
            .at("toolResults")
            .to_json(),
        r#"[{"toolUseId":"t1","content":[{"text":"pineapple"}],"status":"error"}]"#
    );
    assert!(
        current
            .at("userInputMessageContext")
            .at("tools")
            .as_array()
            .is_some()
    );
}

#[test]
fn the_conversation_id_the_effort_and_images_travel_with_the_turn() {
    let image = Block::Image(Image {
        media_type: "image/png".to_string(),
        data: "aGk=".to_string(),
    });
    let turn = Turn {
        effort: "xhigh".to_string(),
        ..asked(vec![user(vec![image, text("Color?")])])
    };
    let sent = body(&turn);
    assert_eq!(
        sent.at("conversationState").text("conversationId"),
        "00000000-0000-4000-8000-000000000001"
    );
    assert_eq!(sent.at("output_config").to_json(), r#"{"effort":"xhigh"}"#);
    let images = sent
        .at("conversationState")
        .at("currentMessage")
        .at("userInputMessage")
        .at("images")
        .to_json();
    assert_eq!(images, r#"[{"format":"png","source":{"bytes":"aGk="}}]"#);
}
