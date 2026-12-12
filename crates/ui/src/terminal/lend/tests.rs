use super::*;
use std::sync::mpsc::channel;

#[test]
fn a_lent_screen_draws_nothing_of_its_own_and_is_drawn_whole_when_taken_back() {
    let (keys, typed) = channel();
    let mut term = Terminal::mirror(Vec::new(), 40, 10, typed);
    term.refresh().unwrap();
    assert_eq!(term.lend().unwrap(), (40, 10));
    term.out.clear();
    term.refresh().unwrap();
    assert!(term.out.is_empty());
    term.lent_write("frame").unwrap();
    keys.send(Key::Text("a".into())).unwrap();
    assert_eq!(term.lent_key(Duration::ZERO), Some(Key::Text("a".into())));
    assert_eq!(term.lent_key(Duration::ZERO), None);
    term.out.clear();
    term.take_back().unwrap();
    let drawn = String::from_utf8_lossy(&term.out).to_string();
    assert!(drawn.starts_with(CLEAR) && drawn.contains("\x1b[1;1H"));
}
