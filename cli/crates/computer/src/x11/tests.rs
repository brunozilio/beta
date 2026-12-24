use super::conn::{Conn, cookie};
use super::wire::{u16_at, u32_at};
use super::{apps, input, keysyms, number, windows};
use crate::port::{Frame, Pointer, Target, Window};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::thread;

const ROOT: u32 = 0x100;
const GONE: u32 = 0xdead;
const XTEST: u8 = 132;

type Seen = Arc<Mutex<Vec<Vec<u8>>>>;

fn reply(detail: u8, extra: &[u8]) -> Vec<u8> {
    let mut reply = vec![0; 32];
    reply[0] = 1;
    reply[1] = detail;
    reply.extend_from_slice(extra);
    reply
}

fn set(reply: &mut [u8], at: usize, value: u32) {
    reply[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn answered(request: &[u8]) -> Option<Vec<u8>> {
    if request[0] == 40 && u32_at(request, 8) == GONE {
        return Some(vec![0; 32]);
    }
    let mut made = match request[0] {
        3 => reply(0, &[0; 12]),
        14 => reply(24, &[]),
        16 | 43 => reply(0, &[]),
        15 | 23 => reply(0, &[]),
        20 => reply(32, &[]),
        40 | 98 => reply(1, &[]),
        130 if request[1] == 0 => reply(0, &[]),
        73 => reply(24, &[1, 2, 3, 0, 4, 5, 6, 0]),
        101 => reply(2, &[0x61, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        _ => return None,
    };
    match request[0] {
        3 => made[26] = 2,
        14 => set(&mut made, 16, 2 | (1 << 16)),
        16 => set(&mut made, 8, 77),
        40 => set(&mut made, 12, 5 | (6 << 16)),
        98 if request[8..].starts_with(b"XTEST") => (made[8], made[9]) = (1, XTEST),
        98 => made[8] = 0,
        _ => {}
    }
    Some(made)
}

fn serve(mut stream: UnixStream, seen: Seen, composite: bool) {
    let mut hello = [0; 12];
    stream.read_exact(&mut hello).unwrap();
    let mut body = vec![0; 72];
    set(&mut body, 8, 0x001f_ffff);
    body[20] = 1;
    body[26] = 8;
    body[27] = 9;
    set(&mut body, 32, ROOT);
    body[52..56].copy_from_slice(&[0x80, 0x07, 0x38, 0x04]);
    let mut head = vec![1, 0, 11, 0, 0, 0];
    head.extend_from_slice(&18u16.to_le_bytes());
    stream.write_all(&head).unwrap();
    stream.write_all(&body).unwrap();
    let mut sequence = 0u16;
    loop {
        let mut start = [0; 4];
        if stream.read_exact(&mut start).is_err() {
            return;
        }
        let mut request = start.to_vec();
        request.resize(usize::from(u16_at(&start, 2)) * 4, 0);
        stream.read_exact(&mut request[4..]).unwrap();
        sequence += 1;
        seen.lock().unwrap().push(request.clone());
        if let Some(mut made) = answered(&request) {
            if composite && request[0] == 98 && request[8..].starts_with(b"Composite") {
                (made[8], made[9]) = (1, 130);
            }
            made[2..4].copy_from_slice(&sequence.to_le_bytes());
            let words = ((made.len() - 32) / 4) as u32;
            set(&mut made, 4, words);
            stream.write_all(&made).unwrap();
        }
    }
}

fn server() -> (Conn, Seen) {
    served(true)
}

fn served(composite: bool) -> (Conn, Seen) {
    let (near, far) = UnixStream::pair().unwrap();
    let seen = Seen::default();
    let heard = Arc::clone(&seen);
    thread::spawn(move || serve(far, heard, composite));
    (Conn::open(near, b"").unwrap(), seen)
}

fn window() -> Window {
    Window {
        owner: None,
        id: 0x200,
        pid: 1,
        app: "edit".to_string(),
        title: String::new(),
        frame: Frame {
            x: 0,
            y: 0,
            width: 2,
            height: 1,
        },
    }
}

#[test]
fn the_screen_and_the_pixels_are_read_from_the_server() {
    let (mut conn, _) = server();
    let screen = windows::displays(&mut conn).unwrap();
    assert_eq!(
        (screen[0].frame.width, screen[0].frame.height),
        (1920, 1080)
    );
    let picture = windows::captured(&mut conn, &window()).unwrap();
    assert_eq!(picture.rgb, [3, 2, 1, 6, 5, 4]);
}

#[test]
fn without_composite_a_window_is_refused_instead_of_read_from_the_screen() {
    let (mut conn, seen) = served(false);
    assert!(windows::captured(&mut conn, &window()).is_err());
    assert!(seen.lock().unwrap().iter().all(|request| request[0] != 73));
}

#[test]
fn a_background_click_goes_to_the_window_and_never_moves_the_real_pointer() {
    let (mut conn, seen) = server();
    let target = Target {
        window: &window(),
        foreground: false,
    };
    input::pointed(&mut conn, target, (10, 20), (Pointer::Press(1), &[])).unwrap();
    let requests = seen.lock().unwrap().clone();
    let sent = requests.iter().find(|request| request[0] == 25).unwrap();
    assert_eq!(u32_at(sent, 4), 0x200);
    assert_eq!((sent[12], sent[13]), (4, 1));
    assert_eq!((u16_at(sent, 32), u16_at(sent, 36)), (10, 5));
    assert!(
        requests
            .iter()
            .all(|request| !matches!(request[0], 41 | 42))
    );
}

#[test]
fn without_a_compositor_a_window_is_blanked_and_repainted_before_its_first_reading() {
    let (mut conn, seen) = server();
    windows::captured(&mut conn, &window()).unwrap();
    windows::captured(&mut conn, &window()).unwrap();
    let requests = seen.lock().unwrap().clone();
    let at = |code: u8| requests.iter().position(|each| each[0] == code).unwrap();
    assert!(at(70) < at(61) && at(61) < at(73));
    assert_eq!(requests.iter().filter(|each| each[0] == 70).count(), 1);
}

#[test]
fn a_background_drag_moves_with_the_button_held() {
    let (mut conn, seen) = server();
    let target = Target {
        window: &window(),
        foreground: false,
    };
    for act in [Pointer::Press(1), Pointer::Move, Pointer::Release(1)] {
        input::pointed(&mut conn, target, (10, 20), (act, &[])).unwrap();
    }
    input::pointed(&mut conn, target, (10, 20), (Pointer::Move, &[])).unwrap();
    let requests = seen.lock().unwrap().clone();
    let sent: Vec<&Vec<u8>> = requests.iter().filter(|each| each[0] == 25).collect();
    let told: Vec<(u32, u16)> = sent
        .iter()
        .map(|each| (u32_at(each, 8), u16_at(each, 40)))
        .collect();
    assert_eq!(told, [(4, 0), (0x2140, 0x100), (8, 0x100), (0x40, 0)]);
}

#[test]
fn a_window_destroyed_under_the_button_does_not_keep_the_next_click() {
    let (mut conn, seen) = server();
    conn.dragged = Some((GONE, 0x100));
    let target = Target {
        window: &window(),
        foreground: false,
    };
    input::pointed(&mut conn, target, (10, 20), (Pointer::Press(1), &[])).unwrap();
    let requests = seen.lock().unwrap().clone();
    let sent = requests.iter().find(|each| each[0] == 25).unwrap();
    assert_eq!((u32_at(sent, 4), u16_at(sent, 40)), (0x200, 0));
}

#[test]
fn a_modifier_alone_is_a_key() {
    assert_eq!(super::keysyms::named("shift"), Some(0xffe1));
    assert_eq!(super::keysyms::named("cmd"), Some(0xffeb));
}

#[test]
fn the_real_button_is_let_go_even_when_the_window_left_the_front() {
    let (mut conn, seen) = server();
    let target = Target {
        window: &window(),
        foreground: true,
    };
    assert!(input::pointed(&mut conn, target, (10, 20), (Pointer::Press(1), &[])).is_err());
    input::pointed(&mut conn, target, (10, 20), (Pointer::Release(1), &[])).unwrap();
    let requests = seen.lock().unwrap().clone();
    let released = |each: &&Vec<u8>| each[0] == XTEST && each[1] == 2 && each[4] == 5;
    assert_eq!(requests.iter().filter(released).count(), 1);
}

#[test]
fn a_borrowed_key_is_given_back_after_the_text() {
    let (mut conn, seen) = server();
    let target = Target {
        window: &window(),
        foreground: false,
    };
    let stopped = AtomicBool::new(true);
    assert!(input::typed(&mut conn, target, "abc", &stopped).is_err());
    let sent = seen.lock().unwrap().clone();
    assert!(sent.iter().all(|each| each[0] != 25));
    input::typed(&mut conn, target, "é", &AtomicBool::new(false)).unwrap();
    let requests = seen.lock().unwrap().clone();
    let changes: Vec<&Vec<u8>> = requests.iter().filter(|each| each[0] == 100).collect();
    assert_eq!(changes.len(), 2);
    assert_eq!((changes[0][4], u32_at(changes[0], 8)), (9, 0xe9));
    assert_eq!((changes[1][4], u32_at(changes[1], 8)), (9, 0));
}

#[test]
fn nothing_is_typed_when_the_window_does_not_come_to_the_front() {
    let (mut conn, seen) = server();
    let target = Target {
        window: &window(),
        foreground: true,
    };
    assert!(input::typed(&mut conn, target, "a", &AtomicBool::new(false)).is_err());
    let requests = seen.lock().unwrap().clone();
    assert!(requests.iter().all(|each| each[0] != 101));
}

#[test]
fn a_clipboard_sent_in_parts_is_refused_instead_of_read_as_its_size() {
    let refused = super::clipboard::received(true, &[0, 0, 16, 0]);
    assert!(refused.unwrap_err().contains("too large"));
    assert_eq!(super::clipboard::received(false, b"hi").unwrap(), "hi");
}

#[test]
fn names_keys_displays_cookies_and_applications_are_read() {
    assert_eq!(number(":0").unwrap(), "0");
    assert_eq!(number("unix:12.0").unwrap(), "12");
    assert!(number("host:0").is_err() && number("").is_err());
    assert_eq!(keysyms::named("Return"), Some(0xff0d));
    assert_eq!(keysyms::named("F5"), Some(0xffc2));
    assert_eq!(keysyms::named("é"), Some(0xe9));
    assert_eq!(keysyms::of('€'), 0x0100_20ac);
    assert_eq!(keysyms::named("nope"), None);
    let mut authority = vec![1, 0, 0, 1, b'h', 0, 1, b'0', 0, 18];
    authority.extend_from_slice(b"MIT-MAGIC-COOKIE-1");
    authority.extend_from_slice(&[0, 2, 9, 8]);
    assert_eq!(cookie(&authority, "0"), [9, 8]);
    assert!(cookie(&authority, "1").is_empty() && cookie(&[1], "0").is_empty());
    let text = "[Desktop Entry]\nName=Editor\nExec=edit --new \"a b\" %U\n[Other]\nName=No\n";
    let entry = apps::entry("org.edit", text).unwrap();
    assert_eq!(entry.app.id, "org.edit");
    assert_eq!(entry.command, ["edit", "--new", "a b"]);
    let merged = apps::merged(&[window()], &[entry]);
    assert_eq!(merged[0].name, "edit");
    assert_eq!(merged[1].name, "Editor");
}

#[test]
fn a_window_takes_the_id_of_the_shortcut_that_opens_it() {
    let shortcut = |stem: &str, exec: &str| {
        let text = format!("[Desktop Entry]\nName=x\nExec={exec}\n");
        apps::entry(stem, &text).unwrap()
    };
    let installed = [
        shortcut("org.gnome.gedit", "gedit %U"),
        shortcut("org.a.term", "one"),
        shortcut("org.b.term", "two"),
    ];
    let named = |class: &str| {
        let open = Window {
            app: class.to_string(),
            ..window()
        };
        super::classes::named(vec![open], &installed)[0].app.clone()
    };
    assert_eq!(named("Gedit"), "org.gnome.gedit");
    assert_eq!(named("Term"), "Term");
    assert_eq!(named("Other"), "Other");
}
