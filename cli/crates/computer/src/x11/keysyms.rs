use super::conn::Conn;
use super::wire::{Request, u32_at};
use crate::keys::Modifier;
use std::thread;
use std::time::Duration;

const RETURN: u32 = 0xff0d;
const TAB: u32 = 0xff09;
const UNICODE: u32 = 0x0100_0000;
const REMAPPED: Duration = Duration::from_millis(20);
const SETTLED: Duration = Duration::from_millis(200);

const NAMED: [(&str, u32); 22] = [
    ("return", RETURN),
    ("enter", RETURN),
    ("tab", TAB),
    ("escape", 0xff1b),
    ("esc", 0xff1b),
    ("backspace", 0xff08),
    ("delete", 0xffff),
    ("space", 0x20),
    ("left", 0xff51),
    ("up", 0xff52),
    ("right", 0xff53),
    ("down", 0xff54),
    ("home", 0xff50),
    ("end", 0xff57),
    ("page_up", 0xff55),
    ("pageup", 0xff55),
    ("page_down", 0xff56),
    ("pagedown", 0xff56),
    ("insert", 0xff63),
    ("menu", 0xff67),
    ("print", 0xff61),
    ("caps_lock", 0xffe5),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code {
    pub key: u8,
    pub shifted: bool,
}

pub fn modifier(modifier: Modifier) -> u32 {
    match modifier {
        Modifier::Shift => 0xffe1,
        Modifier::Ctrl => 0xffe3,
        Modifier::Alt => 0xffe9,
        Modifier::Super => 0xffeb,
    }
}

pub fn of(letter: char) -> u32 {
    match letter {
        '\n' => RETURN,
        '\t' => TAB,
        ' '..='~' | '\u{a0}'..='\u{ff}' => u32::from(letter),
        _ => UNICODE | u32::from(letter),
    }
}

pub fn named(name: &str) -> Option<u32> {
    let mut letters = name.chars();
    if let (Some(only), None) = (letters.next(), letters.next()) {
        return Some(of(only));
    }
    let lower = name.to_ascii_lowercase();
    if let Some(held) = crate::keys::modifier(&lower) {
        return Some(modifier(held));
    }
    if let Some((_, symbol)) = NAMED.iter().find(|(each, _)| *each == lower) {
        return Some(*symbol);
    }
    let number: u32 = lower.strip_prefix('f')?.parse().ok()?;
    (1..=24).contains(&number).then(|| 0xffbd + number)
}

pub fn code(conn: &mut Conn, symbol: u32) -> Result<Code, String> {
    let (first, last) = conn.keycodes;
    let count = last.saturating_sub(first).saturating_add(1);
    let mut request = Request::new(101, 0);
    request.u8(first).u8(count);
    let reply = conn.ask(request)?;
    let per = usize::from(reply.get(1).copied().unwrap_or(0));
    let key = |at: usize| first.saturating_add(at as u8);
    let symbols = |at: usize| (0..per).map(move |column| 32 + (at * per + column) * 4);
    for column in 0..per.min(2) {
        let found = (0..usize::from(count))
            .find(|at| u32_at(&reply, 32 + (at * per + column) * 4) == symbol);
        if let Some(at) = found {
            return Ok(Code {
                key: key(at),
                shifted: column == 1,
            });
        }
    }
    let spare = (0..usize::from(count))
        .rev()
        .find(|at| symbols(*at).all(|offset| u32_at(&reply, offset) == 0));
    let Some(spare) = spare.map(key) else {
        if conn.borrowed.is_empty() {
            return Err("the keyboard map has no free key for that character".to_string());
        }
        restore(conn)?;
        return code(conn, symbol);
    };
    mapped(conn, spare, symbol)?;
    conn.borrowed.push(spare);
    conn.flush()?;
    thread::sleep(REMAPPED);
    Ok(Code {
        key: spare,
        shifted: false,
    })
}

fn mapped(conn: &mut Conn, key: u8, symbol: u32) -> Result<(), String> {
    let mut change = Request::new(100, 1);
    change.u8(key).u8(2).u16(0).u32(symbol).u32(symbol);
    conn.send(change)
}

pub fn restore(conn: &mut Conn) -> Result<(), String> {
    if conn.borrowed.is_empty() {
        return Ok(());
    }
    conn.flush()?;
    thread::sleep(SETTLED);
    for key in std::mem::take(&mut conn.borrowed) {
        mapped(conn, key, 0)?;
    }
    conn.flush()
}
