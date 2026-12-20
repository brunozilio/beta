use super::super::{Event, Terminal};
use crate::echo::Echo;
use crate::keys::{Key, KeyParser};
use std::sync::mpsc::{Sender, channel};

fn told() -> (Sender<Key>, Terminal<Vec<u8>>) {
    let (keys, receiver) = channel();
    let mut term = Terminal::mirror(Vec::new(), 60, 16, receiver);
    term.motion = false;
    term.echoed();
    (keys, term)
}

fn frame(term: &mut Terminal<Vec<u8>>) -> String {
    term.poll_event().unwrap();
    term.refresh().unwrap();
    String::from_utf8(std::mem::take(&mut term.out)).unwrap()
}

fn typed(keys: &Sender<Key>, data: &str) {
    for key in KeyParser::new().feed_whole(data.as_bytes()) {
        keys.send(key).unwrap();
    }
}

fn screen(shown: &mut [Vec<char>], codes: &str) {
    let (mut row, mut column) = (0, 0);
    let mut rest = codes;
    while let Some(first) = rest.chars().next() {
        let Some(code) = rest.strip_prefix("\x1b[") else {
            shown[row][column] = first;
            column += 1;
            rest = &rest[first.len_utf8()..];
            continue;
        };
        let end = code.find(|c: char| c.is_ascii_alphabetic()).unwrap();
        let (body, kind) = (&code[..end], &code[end..=end]);
        if kind == "H" {
            let (to, at) = body.split_once(';').unwrap();
            row = to.parse::<usize>().unwrap() - 1;
            column = at.parse::<usize>().unwrap() - 1;
        }
        if kind == "K" {
            shown[row] = vec![' '; 80];
        }
        rest = &code[end + 1..];
    }
}

fn text(shown: &[Vec<char>]) -> String {
    let rows = shown.iter().map(|row| row.iter().collect::<String>());
    rows.map(|row| format!("{}\n", row.trim_end())).collect()
}

#[test]
fn what_is_drawn_ahead_is_what_the_session_draws_later() {
    let (keys, mut term) = told();
    let mut echo = Echo::default();
    let mut shown = vec![vec![' '; 80]; 16];
    let first = echo.shown(&frame(&mut term));
    screen(&mut shown, &first);
    for data in ["o", "l", "á", " ", "x", "\x7f", "\x7f", "!"] {
        screen(&mut shown, &echo.typed(data));
        typed(&keys, data);
    }
    let ahead = text(&shown);
    assert!(ahead.contains("olá!"), "{ahead}");
    screen(&mut shown, &echo.shown(&frame(&mut term)));
    assert_eq!(text(&shown), ahead);
}

#[test]
fn a_guess_the_session_did_not_follow_is_drawn_over() {
    let (keys, mut term) = told();
    let mut echo = Echo::default();
    let mut shown = vec![vec![' '; 80]; 16];
    screen(&mut shown, &echo.shown(&frame(&mut term)));
    let before = text(&shown);
    screen(&mut shown, &echo.typed("z"));
    assert_ne!(text(&shown), before);
    keys.send(Key::Unknown).unwrap();
    screen(&mut shown, &echo.shown(&frame(&mut term)));
    assert_eq!(text(&shown), before);
}

#[test]
fn no_place_is_told_with_a_dialog_open_or_the_cursor_inside_the_text() {
    let (keys, mut term) = told();
    typed(&keys, "ab");
    frame(&mut term);
    assert!(term.spot().is_some());
    keys.send(Key::Left).unwrap();
    frame(&mut term);
    assert_eq!(term.spot(), None);
    keys.send(Key::End).unwrap();
    frame(&mut term);
    assert!(term.spot().is_some());
    term.dialog = Some(crate::dialog::Dialog::loading("wait", "now"));
    assert_eq!(term.spot(), None);
}

#[test]
fn a_mirror_nobody_asked_to_tell_marks_nothing() {
    let (keys, receiver) = channel();
    let mut term = Terminal::mirror(Vec::new(), 60, 16, receiver);
    typed(&keys, "a");
    assert_eq!(term.poll_event(), Ok(Event::Tick));
    term.refresh().unwrap();
    assert!(
        !String::from_utf8(term.out.clone())
            .unwrap()
            .contains("]5379")
    );
}
