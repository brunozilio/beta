mod apps;
mod classes;
mod clipboard;
mod conn;
mod fresh;
mod input;
mod keysyms;
mod windows;
mod wire;

#[cfg(test)]
mod tests;

use crate::keys::{Chord, Modifier};
use crate::port::{App, Desktop, Display, Picture, Pointer, Target, Window};
use conn::Conn;
use std::fs;
use std::os::unix::net::UnixStream;
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone, Default)]
pub struct Session {
    pub display: String,
    pub authority: String,
    pub home: String,
    pub wayland: bool,
}

pub struct X11 {
    session: Session,
    number: String,
    conn: Conn,
}

fn number(display: &str) -> Result<String, String> {
    let (host, rest) = display.rsplit_once(':').unwrap_or(("-", ""));
    let number = rest.split('.').next().unwrap_or_default();
    let local = host.is_empty() || host == "unix";
    match local && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) {
        true => Ok(number.to_string()),
        false => Err("computer use needs a local X11 display in DISPLAY".to_string()),
    }
}

fn connect(session: &Session, number: &str) -> Result<Conn, String> {
    let socket = format!("/tmp/.X11-unix/X{number}");
    let stream = UnixStream::connect(&socket)
        .map_err(|error| format!("cannot reach the X server at {socket}: {error}"))?;
    let authority = match session.authority.is_empty() {
        true => format!("{}/.Xauthority", session.home),
        false => session.authority.clone(),
    };
    let held = fs::read(authority).unwrap_or_default();
    Conn::open(stream, &conn::cookie(&held, number))
}

impl X11 {
    pub fn open(session: Session) -> Result<X11, String> {
        if session.wayland {
            return Err(
                "computer use works on X11, not on Wayland; log in with an Xorg session"
                    .to_string(),
            );
        }
        let number = number(&session.display)?;
        let conn = connect(&session, &number)?;
        Ok(X11 {
            session,
            number,
            conn,
        })
    }
}

impl Desktop for X11 {
    fn displays(&mut self) -> Result<Vec<Display>, String> {
        windows::displays(&mut self.conn)
    }

    fn apps(&mut self) -> Result<Vec<App>, String> {
        let open = self.windows()?;
        Ok(apps::merged(&open, &apps::installed(&self.session.home)))
    }

    fn windows(&mut self) -> Result<Vec<Window>, String> {
        let open = windows::listed(&mut self.conn)?;
        Ok(classes::named(open, &apps::installed(&self.session.home)))
    }

    fn capture(&mut self, window: &Window) -> Result<Picture, String> {
        windows::captured(&mut self.conn, window)
    }

    fn pointer(
        &mut self,
        target: Target,
        at: (i32, i32),
        act: Pointer,
        held: &[Modifier],
    ) -> Result<(), String> {
        input::pointed(&mut self.conn, target, at, (act, held))
    }

    fn key(&mut self, target: Target, chord: &Chord, down: bool) -> Result<(), String> {
        input::keyed(&mut self.conn, target, chord, down)
    }

    fn text(&mut self, target: Target, text: &str, cancel: &AtomicBool) -> Result<(), String> {
        input::typed(&mut self.conn, target, text, cancel)
    }

    fn launch(&mut self, app: &App) -> Result<(), String> {
        let installed = apps::installed(&self.session.home);
        let entry = installed
            .iter()
            .find(|each| each.app.id.eq_ignore_ascii_case(&app.id));
        apps::launch(entry.ok_or("that application has no command to start it")?)
    }

    fn clipboard(&mut self) -> Result<String, String> {
        clipboard::read(&mut connect(&self.session, &self.number)?)
    }

    fn set_clipboard(&mut self, text: &str) -> Result<(), String> {
        clipboard::own(connect(&self.session, &self.number)?, text.to_string())
    }
}
