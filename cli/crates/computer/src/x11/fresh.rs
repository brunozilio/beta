use super::conn::Conn;
use super::windows::children;
use super::wire::{Request, u16_at, u32_at};
use crate::port::Window;
use std::thread;
use std::time::Duration;

const REPAINT: Duration = Duration::from_millis(300);
const UNMAP_NOTIFY: u8 = 18;
const EVENT_MASK: u32 = 0x800;
const STRUCTURE: u32 = 0x2_0000;
const INPUT_ONLY: u16 = 2;
const FOREGROUND: u32 = 4;
const DEPTH: usize = 32;

fn composited_screen(conn: &mut Conn) -> Result<bool, String> {
    let atom = conn.atom("_NET_WM_CM_S0")?;
    let mut request = Request::new(23, 0);
    request.u32(atom);
    Ok(u32_at(&conn.ask(request)?, 8) != 0)
}

fn forget_unmapped(conn: &mut Conn) -> Result<(), String> {
    conn.flush()?;
    let gone: Vec<u32> = conn
        .events
        .iter()
        .filter(|event| event[0] & 0x7f == UNMAP_NOTIFY)
        .map(|event| u32_at(event, 8))
        .collect();
    conn.events.retain(|event| event[0] & 0x7f != UNMAP_NOTIFY);
    conn.clean
        .retain(|_, (_, chain)| chain.iter().all(|each| !gone.contains(each)));
    Ok(())
}

fn watched(conn: &mut Conn, window: u32) -> Result<Vec<u32>, String> {
    let mut chain = Vec::new();
    let mut at = window;
    while at != 0 && at != conn.root && chain.len() < DEPTH {
        let mut listen = Request::new(2, 0);
        listen.u32(at).u32(EVENT_MASK).u32(STRUCTURE);
        conn.send(listen)?;
        chain.push(at);
        let mut tree = Request::new(15, 0);
        tree.u32(at);
        at = u32_at(&conn.ask(tree)?, 12);
    }
    Ok(chain)
}

fn blanked(conn: &mut Conn, window: u32, size: (u32, u32), depth: usize) -> Result<(), String> {
    let mut attributes = Request::new(3, 0);
    attributes.u32(window);
    if u16_at(&conn.ask(attributes)?, 12) == INPUT_ONLY || depth == 0 {
        return Ok(());
    }
    let brush = conn.new_id();
    let mut made = Request::new(55, 0);
    made.u32(brush).u32(window).u32(FOREGROUND).u32(0);
    conn.send(made)?;
    let mut fill = Request::new(70, 0);
    fill.u32(window).u32(brush).i16(0).i16(0);
    fill.u16(size.0 as u16).u16(size.1 as u16);
    conn.send(fill)?;
    let mut free = Request::new(60, 0);
    free.u32(brush);
    conn.send(free)?;
    let mut expose = Request::new(61, 1);
    expose.u32(window).i16(0).i16(0).u16(0).u16(0);
    conn.send(expose)?;
    for child in children(conn, window)? {
        let mut geometry = Request::new(14, 0);
        geometry.u32(child);
        let reply = conn.ask(geometry)?;
        let inner = (u16_at(&reply, 16).into(), u16_at(&reply, 18).into());
        blanked(conn, child, inner, depth - 1)?;
    }
    Ok(())
}

pub fn repainted(conn: &mut Conn, window: &Window) -> Result<(), String> {
    if composited_screen(conn)? {
        return Ok(());
    }
    forget_unmapped(conn)?;
    let id = window.id as u32;
    let size = (window.frame.width, window.frame.height);
    if conn.clean.get(&id).is_some_and(|(known, _)| *known == size) {
        return Ok(());
    }
    let chain = watched(conn, id)?;
    blanked(conn, id, size, DEPTH)?;
    conn.flush()?;
    thread::sleep(REPAINT);
    conn.clean.insert(id, (size, chain));
    Ok(())
}
