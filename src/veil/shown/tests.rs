use super::{Held, hidden, revealed_input};
use crate::veil::Veil;
use sdk::{Block, Message, Role};

const TOKEN: &str = "ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH";

#[test]
fn what_is_sent_hides_every_text_but_thinking() {
    let veil = Veil::new("k", &json::Value::Null);
    let input = json::parse(&format!(r#"{{"command":"echo {TOKEN}"}}"#)).unwrap();
    let thought = Block::Thinking {
        text: TOKEN.to_string(),
        payload: None,
        origin: None,
    };
    let sent = [Message {
        role: Role::Assistant,
        blocks: vec![
            Block::Text(format!("use {TOKEN}")),
            Block::ToolUse {
                id: "1".to_string(),
                name: "Bash".to_string(),
                input,
            },
            thought.clone(),
        ],
    }];
    let shown = hidden(&veil, &sent);
    let text = format!("{:?}", &shown[0].blocks[..2]);
    assert!(!text.contains(TOKEN) && text.contains("⟦secret:"), "{text}");
    assert_eq!(shown[0].blocks[2], thought);
}

#[test]
fn a_code_split_across_pieces_is_held_until_whole_and_comes_back_as_the_value() {
    let veil = Veil::new("k", &json::Value::Null);
    let code = veil.hide(TOKEN);
    let held = Held::default();
    assert_eq!(held.piece(&veil, "main", "plain", false), None);
    let (head, tail) = code.split_at(code.len() / 2);
    let first = held.piece(&veil, "main", &format!("use {head}"), false);
    assert_eq!(first.as_deref(), Some("use "));
    assert_eq!(held.piece(&veil, "explore-1", "other", false), None);
    let rest = held.piece(&veil, "main", &format!("{tail} now"), false);
    assert_eq!(rest, Some(format!("{TOKEN} now")));
    let open = held.piece(&veil, "main", "⟦secret", false);
    assert_eq!(open.as_deref(), Some(""));
    assert_eq!(
        held.piece(&veil, "main", "", true).as_deref(),
        Some("⟦secret")
    );
}

#[test]
fn a_tool_call_gets_the_real_values_inside_its_json() {
    let veil = Veil::new("k", &json::Value::Null);
    let code = veil.hide("maria.silva@acme.com.br");
    let input = format!(r#"{{"to":"{code}"}}"#);
    let shown = revealed_input(&veil, &input).unwrap();
    let parsed = json::parse(&shown).unwrap();
    assert_eq!(
        parsed.get("to").and_then(json::Value::as_str),
        Some("maria.silva@acme.com.br")
    );
    assert_eq!(revealed_input(&veil, r#"{"to":"x"}"#), None);
}
