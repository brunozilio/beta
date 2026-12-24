use crate::keys::{Chord, Modifier, modifier};
use crate::port::{Pointer, Target, halted};
use apple::quartz::{self, Point, Rect, Sent};
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};

const RETURN: u16 = 36;
const TAB: u16 = 48;
const DOUBLE: Duration = Duration::from_millis(500);
const BETWEEN: Duration = Duration::from_millis(3);
const SWITCH: Duration = Duration::from_secs(1);
const LOOK: Duration = Duration::from_millis(10);
const NOT_IN_FRONT: &str = "that application did not come to the front, so nothing more was sent";

const LETTERS: &str = "asdfghjklqwertyuiopzxcvbnm1234567890-=[]\\;',./`";
const CODES: [u16; 47] = [
    0, 1, 2, 3, 5, 4, 38, 40, 37, 12, 13, 14, 15, 17, 16, 32, 34, 31, 35, 6, 7, 8, 9, 11, 45, 46,
    18, 19, 20, 21, 23, 22, 26, 28, 25, 29, 27, 24, 33, 30, 42, 41, 39, 43, 47, 44, 50,
];
const NAMED: [(&str, u16); 30] = [
    ("return", RETURN),
    ("enter", RETURN),
    ("tab", TAB),
    ("space", 49),
    ("backspace", 51),
    ("escape", 53),
    ("esc", 53),
    ("delete", 117),
    ("home", 115),
    ("end", 119),
    ("page_up", 116),
    ("pageup", 116),
    ("page_down", 121),
    ("pagedown", 121),
    ("left", 123),
    ("right", 124),
    ("down", 125),
    ("up", 126),
    ("f1", 122),
    ("f2", 120),
    ("f3", 99),
    ("f4", 118),
    ("f5", 96),
    ("f6", 97),
    ("f7", 98),
    ("f8", 100),
    ("f9", 101),
    ("f10", 109),
    ("f11", 103),
    ("f12", 111),
];

#[derive(Default)]
pub struct Held {
    button: Option<u8>,
    last: Option<(Instant, (i32, i32), u8)>,
    clicks: i64,
}

fn flags(held: &[Modifier]) -> u64 {
    let bit = |modifier: &Modifier| match modifier {
        Modifier::Shift => 0x2_0000,
        Modifier::Ctrl => 0x4_0000,
        Modifier::Alt => 0x8_0000,
        Modifier::Super => 0x10_0000,
    };
    held.iter().fold(0, |flags, each| flags | bit(each))
}

fn receiver(target: Target) -> Option<i32> {
    (!target.foreground).then(|| i32::try_from(target.window.pid).unwrap_or(0))
}

fn leads(target: Target, at: Option<Point>) -> bool {
    let holds = |bounds: Rect| {
        at.is_none_or(|at| {
            let (x, y) = (at.x - bounds.origin.x, at.y - bounds.origin.y);
            (0.0..bounds.width).contains(&x) && (0.0..bounds.height).contains(&y)
        })
    };
    let listed = quartz::windows();
    let ours = |pid: i32| pid.unsigned_abs() == target.window.pid;
    let first = listed
        .iter()
        .find(|each| (each.layer == 0 || at.is_some() && ours(each.pid)) && holds(each.bounds));
    first.is_some_and(|each| ours(each.pid))
}

fn front(target: Target) -> Result<(), String> {
    if !target.foreground {
        return Ok(());
    }
    quartz::activate(i32::try_from(target.window.pid).unwrap_or(0));
    let since = Instant::now();
    while !leads(target, None) {
        if since.elapsed() > SWITCH {
            return Err(NOT_IN_FRONT.to_string());
        }
        thread::sleep(LOOK);
    }
    Ok(())
}

fn button(number: u8) -> (u32, [u32; 3]) {
    match number {
        1 => (0, [1, 2, 6]),
        3 => (1, [3, 4, 7]),
        _ => (2, [25, 26, 27]),
    }
}

pub fn pointed(
    held_now: &mut Held,
    target: Target,
    at: (i32, i32),
    (act, held): (Pointer, &[Modifier]),
) -> Result<(), String> {
    let fronted = front(target);
    if !matches!(act, Pointer::Release(_)) {
        fronted?;
    }
    let point = Point {
        x: f64::from(at.0),
        y: f64::from(at.1),
    };
    let aimed = matches!(act, Pointer::Press(_) | Pointer::Scroll(..));
    if target.foreground && aimed && !leads(target, Some(point)) {
        return Err("another window covers that point, so nothing was sent".to_string());
    }
    let to = receiver(target);
    let window = u32::try_from(target.window.id).unwrap_or(0);
    let mouse = |kind, number, clicks| Sent::Mouse {
        kind,
        button: number,
        at: point,
        clicks,
        window,
    };
    let sent = match act {
        Pointer::Move => match held_now.button.map(button) {
            Some((number, [_, _, dragged])) => mouse(dragged, number, held_now.clicks),
            None => mouse(5, 0, 0),
        },
        Pointer::Press(pressed) => {
            let again = held_now.last.is_some_and(|(when, place, last)| {
                when.elapsed() < DOUBLE && place == at && last == pressed
            });
            held_now.clicks = if again { held_now.clicks + 1 } else { 1 };
            held_now.last = Some((Instant::now(), at, pressed));
            held_now.button = Some(pressed);
            let (number, [down, _, _]) = button(pressed);
            mouse(down, number, held_now.clicks)
        }
        Pointer::Release(released) => {
            held_now.button = None;
            let (number, [_, up, _]) = button(released);
            mouse(up, number, held_now.clicks)
        }
        Pointer::Scroll(x, y) => Sent::Scroll {
            at: point,
            lines: (-y, -x),
        },
    };
    quartz::post(to, sent, flags(held))
}

fn code(name: &str) -> Option<(u16, bool)> {
    let lower = name.to_lowercase();
    if let Some(held) = modifier(&lower) {
        let code = match held {
            Modifier::Shift => 56,
            Modifier::Ctrl => 59,
            Modifier::Alt => 58,
            Modifier::Super => 55,
        };
        return Some((code, false));
    }
    if let Some((_, code)) = NAMED.iter().find(|(each, _)| *each == lower) {
        return Some((*code, false));
    }
    let mut letters = lower.chars();
    let (Some(only), None) = (letters.next(), letters.next()) else {
        return None;
    };
    let at = LETTERS.chars().position(|each| each == only);
    Some(at.map_or((0, true), |at| (CODES[at], false)))
}

pub fn keyed(target: Target, chord: &Chord, down: bool) -> Result<(), String> {
    if down {
        front(target)?;
    }
    let (code, spelled) =
        code(&chord.key).ok_or_else(|| format!("there is no key named {:?}", chord.key))?;
    let sent = Sent::Key {
        code,
        down,
        text: spelled.then_some(chord.key.as_str()),
    };
    let mut letters = chord.key.chars();
    let capital = matches!(
        (letters.next(), letters.next()),
        (Some(only), None) if only.is_ascii_uppercase()
    );
    let mut held = chord.held.clone();
    if capital && !held.contains(&Modifier::Shift) {
        held.push(Modifier::Shift);
    }
    held.extend(modifier(&chord.key).filter(|_| down));
    quartz::post(receiver(target), sent, flags(&held))
}

pub fn typed(target: Target, text: &str, cancel: &AtomicBool) -> Result<(), String> {
    front(target)?;
    let to = receiver(target);
    let mut room = [0; 4];
    for letter in text.chars().filter(|each| *each != '\r') {
        halted(cancel)?;
        if target.foreground && !leads(target, None) {
            return Err(NOT_IN_FRONT.to_string());
        }
        let (code, spelled) = match letter {
            '\n' => (RETURN, None),
            '\t' => (TAB, None),
            _ => (0, Some(&*letter.encode_utf8(&mut room))),
        };
        for down in [true, false] {
            let sent = Sent::Key {
                code,
                down,
                text: spelled,
            };
            quartz::post(to, sent, 0)?;
        }
        thread::sleep(BETWEEN);
    }
    Ok(())
}
