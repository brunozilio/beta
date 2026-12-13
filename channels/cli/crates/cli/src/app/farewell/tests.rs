use super::*;
use ui::theme::Level;

#[test]
fn the_card_names_the_session_and_the_command_that_brings_it_back_below_the_welcome() {
    let shown = card(&Theme::new(Level::Plain), "Fix the login\x1b[2J", "17-abc");
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!(lines[0], "  Session   Fix the login");
    assert_eq!(
        lines[1],
        format!("  Continue  {} --resume 17-abc", sys::brand::name())
    );
    assert!(!shown.contains('\x1b'));
}

#[test]
fn a_session_without_messages_only_says_it_ended() {
    let shown = ended(&Theme::new(Level::Plain));
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!(lines, ["  Session ended.", ""]);
    assert!(!shown.contains(RESUME));
}
