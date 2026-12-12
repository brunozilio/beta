use super::{Key, PASTE_END, PASTE_START};

fn mouse(button: u8, (row, column): (usize, usize), down: bool) -> String {
    let end = if down { 'M' } else { 'm' };
    format!("\x1b[<{button};{};{}{end}", column + 1, row + 1)
}

fn plain(key: &Key) -> &'static str {
    match key {
        Key::PasteImage => "\x16",
        Key::Expand => "\x0f",
        Key::Remove => "\x18",
        Key::BackTab => "\x1b[Z",
        Key::Enter => "\r",
        Key::Newline => "\n",
        Key::Tab => "\t",
        Key::Backspace => "\x7f",
        Key::Delete => "\x1b[3~",
        Key::Left => "\x1b[D",
        Key::Right => "\x1b[C",
        Key::Up => "\x1b[A",
        Key::Down => "\x1b[B",
        Key::Home => "\x01",
        Key::End => "\x05",
        Key::WordLeft => "\x1bb",
        Key::WordRight => "\x1bf",
        Key::PageUp => "\x1b[5~",
        Key::PageDown => "\x1b[6~",
        Key::KillBefore => "\x15",
        Key::KillAfter => "\x0b",
        Key::KillWord => "\x17",
        Key::Undo => "\x1f",
        Key::Redo => "\x1b[122;10u",
        Key::Escape => "\x1b",
        Key::Interrupt => "\x03",
        Key::Eof => "\x04",
        _ => "",
    }
}

pub fn encode(key: &Key) -> String {
    match key {
        Key::Text(text) => text.clone(),
        Key::Paste(text) => format!("{PASTE_START}{text}{PASTE_END}"),
        Key::WheelUp(row, column) => mouse(64, (*row, *column), true),
        Key::WheelDown(row, column) => mouse(65, (*row, *column), true),
        Key::Press(row, column) => mouse(0, (*row, *column), true),
        Key::Drag(row, column) => mouse(32, (*row, *column), true),
        Key::Release(row, column) => mouse(0, (*row, *column), false),
        other => plain(other).to_string(),
    }
}

#[cfg(test)]
mod tests {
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
}
