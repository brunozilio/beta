use super::{Revealing, hide, reveal};
use json::Value;
use sdk::{Block, Front, Message, Role, Show, Turn, Veil};
use testkit::Screen;

struct Swap;

impl Veil for Swap {
    fn hide(&self, text: &str) -> String {
        text.replace("hunter2", "⟦secret:1⟧")
    }

    fn reveal(&self, text: &str) -> String {
        text.replace("⟦secret:1⟧", "hunter2")
    }
}

fn turn(blocks: Vec<Block>) -> Turn {
    Turn {
        system: "key hunter2".to_string(),
        messages: vec![Message {
            role: Role::User,
            blocks,
        }],
        ..testkit::turn()
    }
}

#[test]
fn what_is_sent_holds_codes_in_the_system_prompt_messages_calls_and_results() {
    let input = json::parse(r#"{"command":"echo hunter2"}"#).unwrap();
    let sent = hide(
        &Swap,
        &turn(vec![
            Block::Text("my pass is hunter2".to_string()),
            Block::ToolUse {
                id: "1".to_string(),
                name: "Bash".to_string(),
                input,
            },
            Block::ToolResult {
                id: "1".to_string(),
                content: "hunter2".to_string(),
                is_error: false,
                images: None,
            },
        ]),
    );
    let text = format!("{} {:?}", sent.system, sent.messages);
    assert!(!text.contains("hunter2"), "{text}");
    assert!(text.contains("⟦secret:1⟧"));
}

#[test]
fn thinking_is_never_changed_so_its_signature_holds() {
    let thinking = Block::Thinking {
        text: "use hunter2".to_string(),
        payload: Some("sig".to_string()),
        origin: None,
    };
    let sent = hide(&Swap, &turn(vec![thinking.clone()]));
    assert_eq!(sent.messages[0].blocks[0], thinking);
}

#[test]
fn the_reply_gets_the_real_value_back_in_text_and_tool_input() {
    let input = json::parse(r#"{"command":"login ⟦secret:1⟧"}"#).unwrap();
    let blocks = reveal(
        &Swap,
        vec![
            Block::Text("done with ⟦secret:1⟧".to_string()),
            Block::ToolUse {
                id: "1".to_string(),
                name: "Bash".to_string(),
                input,
            },
        ],
    );
    assert_eq!(blocks[0], Block::Text("done with hunter2".to_string()));
    let Block::ToolUse { input, .. } = &blocks[1] else {
        panic!("expected a call");
    };
    assert_eq!(
        input.get("command").and_then(Value::as_str),
        Some("login hunter2")
    );
}

#[test]
fn a_code_split_across_pieces_reaches_the_screen_whole_and_revealed() {
    let screen = Screen::default();
    let revealing = Revealing::new(&screen, &Swap);
    for piece in ["the pass ", "is ⟦sec", "ret:1⟧ now", " ⟦"] {
        revealing.show(&Show::Text(piece));
    }
    revealing.flush();
    let shown = screen.said();
    assert!(shown.contains("the pass is hunter2 now ⟦"), "{shown}");
    assert!(!shown.contains("⟦secret"), "{shown}");
}
