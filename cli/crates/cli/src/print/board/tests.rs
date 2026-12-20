use super::{admitted, answer, plain};
use remote::audit::By;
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

fn acting(role: &str) -> By {
    let line = format!(r#"{{"id":"{role}","name":"{role}","role":"{role}","via":"web"}}"#);
    By::read(&json::parse(&line).unwrap()).unwrap()
}

#[test]
fn a_command_or_a_shell_line_from_the_board_runs_only_for_whoever_may_drive_the_session() {
    for line in ["!echo reached", "/usage", "  !id"] {
        for role in ["viewer", "approver"] {
            let refused = admitted(line.trim(), Some(&acting(role))).unwrap_err();
            assert!(refused.contains("operator"), "{refused}");
        }
        for role in ["operator", "admin", "owner"] {
            assert!(
                admitted(line.trim(), Some(&acting(role))).is_ok(),
                "{line} {role}"
            );
        }
        assert!(admitted(line.trim(), None).is_ok());
    }
    assert!(admitted("fix the bug", Some(&acting("approver"))).is_ok());
}
