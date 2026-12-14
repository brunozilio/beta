use super::{estimate, head};
use crate::turn::{Block, Image, Message, Role};

fn user(text: &str) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::Text(text.to_string())],
    }
}

#[test]
fn the_estimate_counts_four_bytes_a_token() {
    assert_eq!(estimate(&[user("abcd"), user("abcde")]), 1 + 2);
}

#[test]
fn the_estimate_counts_the_images_of_a_tool_result() {
    let shot = Message {
        role: Role::User,
        blocks: vec![Block::ToolResult {
            id: "id".to_string(),
            content: "abcd".to_string(),
            is_error: false,
            images: Some(vec![Image {
                media_type: "image/png".to_string(),
                data: "AAAA".to_string(),
            }]),
        }],
    };
    assert_eq!(estimate(&[shot]), 1 + 1_500);
}

#[test]
fn a_head_keeps_whole_characters_and_says_how_much_was_left_out() {
    assert_eq!(head("short", 10), "short");
    assert_eq!(head("aé", 2), "a ... [2 more bytes]");
}
