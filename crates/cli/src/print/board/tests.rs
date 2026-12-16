use super::{answer, plain};
use sdk::{Block, Message, Role};

fn said(role: Role, blocks: Vec<Block>) -> Message {
    Message { role, blocks }
}

#[test]
fn the_answer_is_the_text_of_the_last_reply_and_nothing_when_the_model_did_not_answer() {
    let asked = said(Role::User, vec![Block::Text("hi".to_string())]);
    let replied = said(
        Role::Assistant,
        vec![
            Block::Text("Done".to_string()),
            Block::Text(".".to_string()),
        ],
    );
    assert_eq!(answer(&[asked.clone(), replied]), "Done.");
    assert_eq!(answer(&[asked]), "");
    assert_eq!(answer(&[]), "");
}

#[test]
fn only_a_line_that_is_no_command_and_no_shell_goes_to_the_agent() {
    assert!(plain("fix the bug"));
    assert!(!plain("/usage"));
    assert!(!plain("!ls"));
}
