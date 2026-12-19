use super::*;
use crate::keys::KeyParser;

#[test]
fn every_key_a_person_types_reads_back_as_itself() {
    let typed = [
        Key::Text("héllo".into()),
        Key::Paste("a\nb".into()),
        Key::PasteImage,
        Key::Expand,
        Key::BackTab,
        Key::Enter,
        Key::Newline,
        Key::Tab,
        Key::Backspace,
        Key::Delete,
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
        Key::WordLeft,
        Key::WordRight,
        Key::PageUp,
        Key::PageDown,
        Key::WheelUp(2, 5),
        Key::WheelDown(8, 1),
        Key::Press(3, 7),
        Key::Drag(4, 9),
        Key::Release(4, 9),
        Key::KillBefore,
        Key::KillAfter,
        Key::KillWord,
        Key::Undo,
        Key::Redo,
        Key::Remove,
        Key::Interrupt,
        Key::Eof,
        Key::Escape,
    ];
    for key in typed {
        assert_eq!(
            KeyParser::new().feed_whole(encode(&key).as_bytes()),
            vec![key.clone()],
            "{key:?}"
        );
    }
    assert_eq!(
        encode(&Key::Resize {
            columns: 1,
            rows: 1
        }),
        ""
    );
}
