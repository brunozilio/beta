use super::conn::Conn;
use super::fresh;
use super::wire::{Request, i16_at, u16_at, u32_at};
use crate::port::{Display, Frame, Picture, Window};

const VIEWABLE: u8 = 2;
const WHOLE_PLANES: u32 = u32::MAX;

pub fn translated(
    conn: &mut Conn,
    (from, to): (u32, u32),
    (x, y): (i32, i32),
) -> Result<((i32, i32), u32), String> {
    let mut request = Request::new(40, 0);
    request.u32(from).u32(to).i16(x).i16(y);
    let reply = conn.ask(request)?;
    let at = (i16_at(&reply, 12), i16_at(&reply, 14));
    Ok((at, u32_at(&reply, 8)))
}

pub fn children(conn: &mut Conn, window: u32) -> Result<Vec<u32>, String> {
    let mut request = Request::new(15, 0);
    request.u32(window);
    let reply = conn.ask(request)?;
    let count = usize::from(u16_at(&reply, 16));
    Ok((0..count).map(|at| u32_at(&reply, 32 + at * 4)).collect())
}

fn attributes(conn: &mut Conn, window: u32) -> Result<(bool, bool), String> {
    let mut request = Request::new(3, 0);
    request.u32(window);
    let reply = conn.ask(request)?;
    Ok((reply.get(26) == Some(&VIEWABLE), reply.get(27) == Some(&1)))
}

fn frame(conn: &mut Conn, window: u32) -> Result<Frame, String> {
    let mut request = Request::new(14, 0);
    request.u32(window);
    let reply = conn.ask(request)?;
    let (width, height) = (u16_at(&reply, 16), u16_at(&reply, 18));
    let root = conn.root;
    let ((x, y), _) = translated(conn, (window, root), (0, 0))?;
    Ok(Frame {
        x,
        y,
        width: u32::from(width),
        height: u32::from(height),
    })
}

fn class(conn: &mut Conn, window: u32) -> Result<String, String> {
    let value = conn.property(window, "WM_CLASS")?;
    let mut parts = value
        .split(|byte| *byte == 0)
        .filter(|each| !each.is_empty());
    let (instance, class) = (parts.next(), parts.next());
    let named = class.or(instance).unwrap_or_default();
    Ok(String::from_utf8_lossy(named).into_owned())
}

fn window(conn: &mut Conn, id: u32) -> Result<Option<Window>, String> {
    if !attributes(conn, id)?.0 {
        return Ok(None);
    }
    let app = class(conn, id)?;
    if app.is_empty() {
        return Ok(None);
    }
    let mut title = conn.property(id, "_NET_WM_NAME")?;
    if title.is_empty() {
        title = conn.property(id, "WM_NAME")?;
    }
    let pid = conn.numbers(id, "_NET_WM_PID")?;
    Ok(Some(Window {
        owner: None,
        id: u64::from(id),
        pid: pid.first().copied().unwrap_or(0),
        app,
        title: String::from_utf8_lossy(&title).into_owned(),
        frame: frame(conn, id)?,
    }))
}

pub fn listed(conn: &mut Conn) -> Result<Vec<Window>, String> {
    let root = conn.root;
    let mut ids = conn.numbers(root, "_NET_CLIENT_LIST_STACKING")?;
    if ids.is_empty() {
        ids = children(conn, root)?;
    }
    let mut found = Vec::new();
    for id in ids.into_iter().rev() {
        if let Ok(Some(window)) = window(conn, id) {
            found.push(window);
        }
    }
    let mut popups = popups(conn, &found)?;
    popups.append(&mut found);
    Ok(popups)
}

fn popup(conn: &mut Conn, id: u32, owners: &[Window]) -> Result<Option<Window>, String> {
    if attributes(conn, id)? != (true, true) {
        return Ok(None);
    }
    let pid = conn.numbers(id, "_NET_WM_PID")?.first().copied();
    let parent = conn.numbers(id, "WM_TRANSIENT_FOR")?.first().copied();
    let app = class(conn, id)?;
    let owner = owners
        .iter()
        .find(|each| parent.map(u64::from) == Some(each.id))
        .or_else(|| {
            owners
                .iter()
                .find(|each| each.pid != 0 && pid == Some(each.pid))
        })
        .or_else(|| {
            owners
                .iter()
                .find(|each| !app.is_empty() && each.app == app)
        });
    let Some(owner) = owner else {
        return Ok(None);
    };
    Ok(Some(Window {
        owner: Some(owner.id),
        id: u64::from(id),
        pid: owner.pid,
        app: owner.app.clone(),
        title: String::new(),
        frame: frame(conn, id)?,
    }))
}

fn popups(conn: &mut Conn, owners: &[Window]) -> Result<Vec<Window>, String> {
    let root = conn.root;
    let mut found = Vec::new();
    for id in children(conn, root)?.into_iter().rev() {
        let known = owners.iter().any(|each| each.id == u64::from(id));
        if known {
            continue;
        }
        if let Ok(Some(window)) = popup(conn, id, owners) {
            found.push(window);
        }
    }
    Ok(found)
}

fn composited(conn: &mut Conn, window: u32) -> Result<Option<u32>, String> {
    let Some(composite) = conn.extension("Composite")? else {
        return Ok(None);
    };
    let mut version = Request::new(composite, 0);
    version.u32(0).u32(4);
    conn.ask(version)?;
    if conn.redirected.insert(window) {
        let mut redirect = Request::new(composite, 1);
        redirect.u32(window).u8(0);
        conn.send(redirect)?;
    }
    let pixmap = conn.new_id();
    let mut name = Request::new(composite, 6);
    name.u32(window).u32(pixmap);
    conn.send(name)?;
    Ok(Some(pixmap))
}

fn image(conn: &mut Conn, drawable: u32, frame: Frame) -> Result<Picture, String> {
    let (width, height) = (frame.width, frame.height);
    let mut request = Request::new(73, 2);
    request.u32(drawable).i16(0).i16(0);
    request
        .u16(width as u16)
        .u16(height as u16)
        .u32(WHOLE_PLANES);
    let reply = conn.ask(request)?;
    let pixels = reply.get(32..).unwrap_or_default();
    let wanted = width as usize * height as usize;
    let (pixels, _) = pixels.as_chunks::<4>();
    if pixels.len() < wanted {
        return Err("the screen has a colour depth this program cannot read".to_string());
    }
    let most_first = conn.most_first;
    let rgb = pixels[..wanted]
        .iter()
        .flat_map(|[a, b, c, d]| match most_first {
            true => [*b, *c, *d],
            false => [*c, *b, *a],
        });
    Ok(Picture {
        width,
        height,
        rgb: rgb.collect(),
    })
}

pub fn captured(conn: &mut Conn, window: &Window) -> Result<Picture, String> {
    taken(conn, window).or_else(|problem| {
        let id = window.id as u32;
        if !conn.redirected.remove(&id) {
            return Err(problem);
        }
        conn.clean.remove(&id);
        taken(conn, window)
    })
}

fn taken(conn: &mut Conn, window: &Window) -> Result<Picture, String> {
    let id = window.id as u32;
    let frame = window.frame;
    let pixmap = composited(conn, id)?.ok_or(
        "this X server has no Composite extension, so one window cannot be captured without showing the others",
    )?;
    fresh::repainted(conn, window)?;
    let taken = image(conn, pixmap, frame);
    let mut free = Request::new(54, 0);
    free.u32(pixmap);
    conn.send(free)?;
    taken
}

pub fn displays(conn: &mut Conn) -> Result<Vec<Display>, String> {
    let whole = Display {
        name: "screen".to_string(),
        frame: Frame {
            x: 0,
            y: 0,
            width: u32::from(conn.width),
            height: u32::from(conn.height),
        },
    };
    let Some(randr) = conn.extension("RANDR")? else {
        return Ok(vec![whole]);
    };
    let mut version = Request::new(randr, 0);
    version.u32(1).u32(5);
    conn.ask(version)?;
    let mut monitors = Request::new(randr, 42);
    monitors.u32(conn.root).u8(1);
    let reply = conn.ask(monitors)?;
    let (mut found, mut at) = (Vec::new(), 32);
    for _ in 0..u32_at(&reply, 12).min(16) {
        let (atom, primary) = (u32_at(&reply, at), reply.get(at + 4) == Some(&1));
        let outputs = usize::from(u16_at(&reply, at + 6));
        let frame = Frame {
            x: i16_at(&reply, at + 8),
            y: i16_at(&reply, at + 10),
            width: u32::from(u16_at(&reply, at + 12)),
            height: u32::from(u16_at(&reply, at + 14)),
        };
        at += 24 + outputs * 4;
        let mut request = Request::new(17, 0);
        request.u32(atom);
        let name = conn.ask(request)?;
        let length = usize::from(u16_at(&name, 8));
        let name = name.get(32..32 + length).unwrap_or_default();
        let display = Display {
            name: String::from_utf8_lossy(name).into_owned(),
            frame,
        };
        match primary {
            true => found.insert(0, display),
            false => found.push(display),
        }
    }
    if found.is_empty() {
        found.push(whole);
    }
    Ok(found)
}
