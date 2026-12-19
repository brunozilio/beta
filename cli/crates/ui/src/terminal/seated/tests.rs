use super::super::Terminal;
use crate::theme::Theme;
use std::sync::mpsc::channel;

#[test]
fn only_a_mirror_seated_at_a_terminal_names_its_window_and_takes_its_colours() {
    let (_keys, receiver) = channel();
    let mut phone = Terminal::mirror(Vec::new(), 40, 12, receiver);
    phone.name("a task");
    assert!(phone.outbox.is_empty());
    let (_keys, receiver) = channel();
    let mut seated = Terminal::mirror(Vec::new(), 40, 12, receiver);
    seated.seat(Theme::named("ansi256", "light"), None);
    seated.name("a task");
    assert!(seated.outbox.contains("a task"));
    assert_eq!(seated.theme().names(), ("ansi256", "light"));
}
