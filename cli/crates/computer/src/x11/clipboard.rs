use super::conn::Conn;
use super::wire::{Request, u32_at};
use std::thread;

const SELECTION_CLEAR: u8 = 29;
const SELECTION_REQUEST: u8 = 30;
const SELECTION_NOTIFY: u8 = 31;
const INPUT_ONLY: u16 = 2;
const ATOM: u32 = 4;

fn window(conn: &mut Conn) -> Result<u32, String> {
    let id = conn.new_id();
    let mut request = Request::new(1, 0);
    request.u32(id).u32(conn.root);
    request.i16(0).i16(0).u16(1).u16(1).u16(0).u16(INPUT_ONLY);
    request.u32(0).u32(0);
    conn.send(request)?;
    Ok(id)
}

pub fn read(conn: &mut Conn) -> Result<String, String> {
    let selection = conn.atom("CLIPBOARD")?;
    let target = conn.atom("UTF8_STRING")?;
    let property = conn.atom("_COMPUTER_PASTE")?;
    let mut owner = Request::new(23, 0);
    owner.u32(selection);
    if u32_at(&conn.ask(owner)?, 8) == 0 {
        return Ok(String::new());
    }
    let asker = window(conn)?;
    let mut request = Request::new(24, 0);
    request.u32(asker).u32(selection).u32(target);
    request.u32(property).u32(0);
    conn.send(request)?;
    loop {
        let event = conn.event()?;
        if event[0] & 0x7f != SELECTION_NOTIFY {
            continue;
        }
        if u32_at(&event, 20) == 0 {
            return Err("the clipboard holds no text".to_string());
        }
        let (kind, value) = conn.typed_property(asker, "_COMPUTER_PASTE")?;
        let parts = conn.atom("INCR")?;
        return received(kind == parts, &value);
    }
}

pub fn received(in_parts: bool, value: &[u8]) -> Result<String, String> {
    match in_parts {
        true => Err("the clipboard text is too large to be read here".to_string()),
        false => Ok(String::from_utf8_lossy(value).into_owned()),
    }
}

fn answer(conn: &mut Conn, asked: &[u8; 32], text: &[u8]) -> Result<(), String> {
    let text_type = conn.atom("UTF8_STRING")?;
    let targets = conn.atom("TARGETS")?;
    let (requestor, selection) = (u32_at(asked, 12), u32_at(asked, 16));
    let (target, mut property) = (u32_at(asked, 20), u32_at(asked, 24));
    if property == 0 {
        property = target;
    }
    let mut change = Request::new(18, 0);
    change.u32(requestor).u32(property);
    if target == targets {
        change.u32(ATOM).u32(32).u32(2).u32(targets).u32(text_type);
        conn.send(change)?;
    } else if target == text_type {
        change
            .u32(text_type)
            .u32(8)
            .u32(text.len() as u32)
            .bytes(text);
        conn.send(change)?;
    } else {
        property = 0;
    }
    let mut notify = Request::new(25, 0);
    notify.u32(requestor).u32(0);
    notify
        .u8(SELECTION_NOTIFY)
        .u8(0)
        .u16(0)
        .u32(u32_at(asked, 4));
    notify
        .u32(requestor)
        .u32(selection)
        .u32(target)
        .u32(property);
    notify.u32(0).u32(0);
    conn.send(notify)?;
    conn.flush()
}

pub fn own(mut conn: Conn, text: String) -> Result<(), String> {
    if text.len() > 200_000 {
        return Err("that text is too long for the clipboard".to_string());
    }
    let selection = conn.atom("CLIPBOARD")?;
    let owner = window(&mut conn)?;
    let mut request = Request::new(22, 0);
    request.u32(owner).u32(selection).u32(0);
    conn.send(request)?;
    conn.flush()?;
    conn.patient(None)?;
    thread::spawn(move || {
        while let Ok(event) = conn.event() {
            match event[0] & 0x7f {
                SELECTION_CLEAR => return,
                SELECTION_REQUEST if answer(&mut conn, &event, text.as_bytes()).is_err() => return,
                _ => {}
            }
        }
    });
    Ok(())
}
