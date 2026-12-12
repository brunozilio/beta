use super::asking;
use sdk::{Block, Message, Role};

fn said(role: Role, text: &str) -> Message {
    Message {
        role,
        blocks: vec![Block::Text(text.to_string())],
    }
}

#[test]
fn the_instructions_join_the_last_user_message_so_roles_still_alternate() {
    let older = vec![
        said(Role::User, "one"),
        said(Role::Assistant, "two"),
        said(Role::User, "three"),
    ];
    let asked = asking(&older, "summarize");
    assert_eq!(asked[..2], older[..2]);
    assert_eq!(asked.len(), 3);
    assert_eq!(
        asked[2].blocks,
        vec![
            Block::Text("three".to_string()),
            Block::Reminder("summarize".to_string())
        ]
    );
}

#[test]
fn the_instructions_are_a_user_message_of_their_own_after_an_answer() {
    let older = vec![said(Role::User, "one"), said(Role::Assistant, "two")];
    let asked = asking(&older, "summarize");
    assert_eq!(asked[..2], older[..]);
    assert_eq!(asked[2].role, Role::User);
    assert_eq!(
        asked[2].blocks,
        vec![Block::Reminder("summarize".to_string())]
    );
}
