use super::conn::Conn;
use super::keysyms::{self, Code};
use super::windows::translated;
use super::wire::Request;
use crate::keys::{Chord, Modifier};
use crate::port::{Pointer, Target, halted};
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};

const SWITCH: Duration = Duration::from_secs(1);
const LOOK: Duration = Duration::from_millis(10);
const NOT_IN_FRONT: &str = "that application did not come to the front, so nothing more was sent";

const KEY_PRESS: u8 = 2;
const KEY_RELEASE: u8 = 3;
const BUTTON_PRESS: u8 = 4;
const BUTTON_RELEASE: u8 = 5;
const MOTION: u8 = 6;
const CLIENT_MESSAGE: u8 = 33;
const ROOT_MASK: u32 = 0x18_0000;
const DEPTH: usize = 32;
const BUTTONS: u16 = 0x1f00;
const BUTTON_MOTION: u32 = 0x2000;

fn mask(kind: u8) -> u32 {
    match kind {
        KEY_PRESS => 1,
        KEY_RELEASE => 2,
        BUTTON_PRESS => 4,
        BUTTON_RELEASE => 8,
        _ => 0x40,
    }
}

fn state(held: &[Modifier]) -> u16 {
    let bit = |modifier: &Modifier| match modifier {
        Modifier::Shift => 1,
        Modifier::Ctrl => 4,
        Modifier::Alt => 8,
        Modifier::Super => 64,
    };
    held.iter().fold(0, |state, each| state | bit(each))
}

fn deepest(conn: &mut Conn, window: u32, at: (i32, i32)) -> Result<(u32, (i32, i32)), String> {
    let root = conn.root;
    let mut found = window;
    for _ in 0..DEPTH {
        let (inside, child) = translated(conn, (root, found), at)?;
        if child == 0 {
            return Ok((found, inside));
        }
        found = child;
    }
    let (inside, _) = translated(conn, (root, found), at)?;
    Ok((found, inside))
}

fn event(
    conn: &mut Conn,
    (kind, detail): (u8, u8),
    (window, at, inside): (u32, (i32, i32), (i32, i32)),
    state: u16,
) -> Result<(), String> {
    let buttons = state & BUTTONS;
    let dragging = match kind == MOTION && buttons != 0 {
        true => BUTTON_MOTION | u32::from(buttons),
        false => 0,
    };
    let mut request = Request::new(25, 1);
    request.u32(window).u32(mask(kind) | dragging);
    request.u8(kind).u8(detail).u16(0).u32(0);
    request.u32(conn.root).u32(window).u32(0);
    request.i16(at.0).i16(at.1).i16(inside.0).i16(inside.1);
    request.u16(state).u8(1).u8(0);
    conn.send(request)
}

fn fake(conn: &mut Conn, (kind, detail): (u8, u8), at: (i32, i32)) -> Result<(), String> {
    let test = conn
        .extension("XTEST")?
        .ok_or("this X server has no XTEST extension, so the real pointer cannot be driven")?;
    let mut request = Request::new(test, 2);
    request.u8(kind).u8(detail).u16(0).u32(0);
    let root = if kind == MOTION { conn.root } else { 0 };
    request.u32(root).u32(0).u32(0);
    request.i16(at.0).i16(at.1).u32(0).u32(0);
    conn.send(request)
}

fn leading(target: Target) -> u32 {
    target.window.owner.unwrap_or(target.window.id) as u32
}

fn activate(conn: &mut Conn, window: u32) -> Result<(), String> {
    if active_is(conn, window)? {
        return Ok(());
    }
    let active = conn.atom("_NET_ACTIVE_WINDOW")?;
    let mut request = Request::new(25, 0);
    request.u32(conn.root).u32(ROOT_MASK);
    request.u8(CLIENT_MESSAGE).u8(32).u16(0);
    request.u32(window).u32(active);
    request.u32(2).u32(0).u32(0).u32(0).u32(0);
    conn.send(request)?;
    conn.flush()?;
    let since = Instant::now();
    while !active_is(conn, window)? {
        if since.elapsed() > SWITCH {
            return Err(NOT_IN_FRONT.to_string());
        }
        thread::sleep(LOOK);
    }
    Ok(())
}

fn active_is(conn: &mut Conn, window: u32) -> Result<bool, String> {
    let root = conn.root;
    let active = conn.numbers(root, "_NET_ACTIVE_WINDOW")?;
    Ok(active.first() == Some(&window))
}

fn under(conn: &mut Conn, window: u32, at: (i32, i32)) -> Result<bool, String> {
    let root = conn.root;
    let mut found = root;
    for _ in 0..DEPTH {
        let (_, child) = translated(conn, (root, found), at)?;
        if child == 0 || child == window {
            return Ok(child == window);
        }
        found = child;
    }
    Ok(false)
}

fn buttons(act: Pointer) -> Vec<(u8, u8)> {
    let wheel = |button: u8, times: i32| {
        let click = [(BUTTON_PRESS, button), (BUTTON_RELEASE, button)];
        (0..times.unsigned_abs()).flat_map(move |_| click)
    };
    match act {
        Pointer::Move => vec![(MOTION, 0)],
        Pointer::Press(button) => vec![(BUTTON_PRESS, button)],
        Pointer::Release(button) => vec![(BUTTON_RELEASE, button)],
        Pointer::Scroll(x, y) => wheel(if y < 0 { 4 } else { 5 }, y)
            .chain(wheel(if x < 0 { 6 } else { 7 }, x))
            .collect(),
    }
}

pub fn pointed(
    conn: &mut Conn,
    target: Target,
    at: (i32, i32),
    (act, held): (Pointer, &[Modifier]),
) -> Result<(), String> {
    let window = target.window.id as u32;
    if target.foreground {
        let fronted = activate(conn, leading(target));
        if !matches!(act, Pointer::Release(_)) {
            fronted?;
        }
        let aimed = matches!(act, Pointer::Press(_) | Pointer::Scroll(..));
        if aimed && !under(conn, window, at)? {
            return Err("another window covers that point, so nothing was sent".to_string());
        }
        let keys = modifier_codes(conn, held)?;
        for code in &keys {
            fake(conn, (KEY_PRESS, *code), at)?;
        }
        fake(conn, (MOTION, 0), at)?;
        for sent in buttons(act).into_iter().filter(|(kind, _)| *kind != MOTION) {
            fake(conn, sent, at)?;
        }
        for code in keys.iter().rev() {
            fake(conn, (KEY_RELEASE, *code), at)?;
        }
        return conn.flush();
    }
    let (child, inside) = match held_window(conn, at) {
        Some(kept) => kept,
        None => {
            conn.dragged = None;
            deepest(conn, window, at)?
        }
    };
    for (kind, button) in buttons(act) {
        let down = conn.dragged.map_or(0, |(_, down)| down);
        event(
            conn,
            (kind, button),
            (child, at, inside),
            state(held) | down,
        )?;
        let bit = match button {
            1..=3 => 1 << (7 + button),
            _ => 0,
        };
        let down = match kind {
            BUTTON_PRESS => down | bit,
            BUTTON_RELEASE => down & !bit,
            _ => down,
        };
        conn.dragged = (down != 0).then_some((child, down));
    }
    conn.flush()
}

fn held_window(conn: &mut Conn, at: (i32, i32)) -> Option<(u32, (i32, i32))> {
    let (child, _) = conn.dragged?;
    let root = conn.root;
    let (inside, _) = translated(conn, (root, child), at).ok()?;
    Some((child, inside))
}

fn modifier_codes(conn: &mut Conn, held: &[Modifier]) -> Result<Vec<u8>, String> {
    let symbols = held.iter().map(|each| keysyms::modifier(*each));
    symbols
        .map(|symbol| keysyms::code(conn, symbol).map(|code| code.key))
        .collect()
}

fn stroke(
    conn: &mut Conn,
    target: Target,
    (kind, code): (u8, u8),
    state: u16,
) -> Result<(), String> {
    let window = target.window.id as u32;
    match target.foreground {
        true => fake(conn, (kind, code), (0, 0)),
        false => event(conn, (kind, code), (window, (0, 0), (0, 0)), state),
    }
}

fn tapped(
    conn: &mut Conn,
    target: Target,
    (code, held): (Code, &[Modifier]),
    down: bool,
) -> Result<(), String> {
    let mut held = held.to_vec();
    if code.shifted && !held.contains(&Modifier::Shift) {
        held.push(Modifier::Shift);
    }
    let modifiers = modifier_codes(conn, &held)?;
    let state = state(&held);
    if down {
        for each in &modifiers {
            stroke(conn, target, (KEY_PRESS, *each), state)?;
        }
        return stroke(conn, target, (KEY_PRESS, code.key), state);
    }
    stroke(conn, target, (KEY_RELEASE, code.key), state)?;
    for each in modifiers.iter().rev() {
        stroke(conn, target, (KEY_RELEASE, *each), state)?;
    }
    Ok(())
}

pub fn keyed(conn: &mut Conn, target: Target, chord: &Chord, down: bool) -> Result<(), String> {
    if target.foreground && down {
        activate(conn, leading(target))?;
    }
    let symbol = keysyms::named(&chord.key)
        .ok_or_else(|| format!("there is no key named {:?}", chord.key))?;
    let code = keysyms::code(conn, symbol)?;
    let sent = tapped(conn, target, (code, &chord.held), down).and_then(|()| conn.flush());
    if !down || sent.is_err() {
        keysyms::restore(conn)?;
    }
    sent
}

pub fn typed(
    conn: &mut Conn,
    target: Target,
    text: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if target.foreground {
        activate(conn, leading(target))?;
    }
    let sent = spelled(conn, target, text, cancel);
    keysyms::restore(conn)?;
    sent
}

fn spelled(conn: &mut Conn, target: Target, text: &str, cancel: &AtomicBool) -> Result<(), String> {
    for letter in text.chars().filter(|each| *each != '\r') {
        halted(cancel)?;
        if target.foreground && !active_is(conn, leading(target))? {
            return Err(NOT_IN_FRONT.to_string());
        }
        let code = keysyms::code(conn, keysyms::of(letter))?;
        tapped(conn, target, (code, &[]), true)?;
        tapped(conn, target, (code, &[]), false)?;
        conn.flush()?;
    }
    Ok(())
}
