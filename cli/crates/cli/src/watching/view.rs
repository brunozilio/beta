use crate::screen::Screen;
use crate::voice::live::Relay;
use remote::{Listed, Seat, Seen, Viewer};
use std::io::Write;
use std::path::Path;
use std::time::Duration;
use ui::echo::Echo;
use ui::keys::{Key, encode};
use ui::terminal::Lent;

const KEY_WAIT: Duration = Duration::from_millis(4);
pub const CLEAR: &str = "\x1b[2J";

pub struct Driving<'a> {
    pub escape_leaves: bool,
    pub eof_leaves: bool,
    pub listed: &'a mut dyn FnMut(Vec<Listed>),
    pub echo: Option<Echo>,
    pub voice: Option<&'a Relay>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Driven {
    Left,
    Back,
    Closed,
    Lost,
    Connect(String),
    Disconnect,
    Visit { workspace: String, session: String },
}

pub fn seat<W: Write + Send + 'static>(screen: &Screen<W>, holds: bool) -> Seat {
    let theme = screen.lent_theme();
    let (level, shade) = theme.names();
    Seat {
        holds,
        echoes: false,
        speaks: false,
        level: level.to_string(),
        shade: shade.to_string(),
    }
}

pub fn view<W: Write + Send + 'static>(
    screen: &Screen<W>,
    home: &Path,
    (workspace, session): (&str, &str),
) -> Result<(), String> {
    let mut viewer = Viewer::connect(home)?.carrying(crate::app::launcher::inherited());
    let running = viewer.sessions()?.iter().any(|each| each.id == session);
    let session = if running {
        session.to_string()
    } else {
        viewer.reopen(workspace, session)?
    };
    let mut size = screen.lend()?;
    let mut driving = Driving {
        escape_leaves: true,
        eof_leaves: true,
        listed: &mut |_| {},
        echo: None,
        voice: None,
    };
    let driven = viewer
        .open(&session, size, &seat(screen, false))
        .and_then(|()| drive(screen, &mut viewer, &mut size, &mut driving));
    screen.take_back()?;
    driven.map(|_| ())
}

fn spoke<W: Write + Send + 'static>(
    screen: &Screen<W>,
    viewer: &Viewer,
    voice: Option<&Relay>,
    seen: Seen,
) -> Result<(), String> {
    let Some(voice) = voice else {
        return Ok(());
    };
    match seen {
        Seen::Voice(name) => {
            if let Err(problem) = voice.turn(&name) {
                let (_, rows) = screen.lent_size();
                let told = words::translate(&problem);
                screen.lent_write(&format!("\x1b[{rows};1H\x1b[0m\x1b[2K  {told}"))?;
            }
        }
        Seen::Spoken { kind, text } => voice.speak(&kind, &text),
        _ => {}
    }
    for said in voice.heard() {
        viewer.say(viewer.session(), &said)?;
    }
    Ok(())
}

fn heard<W: Write + Send + 'static>(
    screen: &Screen<W>,
    viewer: &mut Viewer,
    driving: &mut Driving,
) -> Result<Option<Driven>, String> {
    loop {
        match viewer.next(Duration::ZERO) {
            Seen::Screen(data) => match &mut driving.echo {
                Some(echo) => screen.lent_write(&echo.shown(&data))?,
                None => screen.lent_write(&data)?,
            },
            Seen::Sessions(listed) => (driving.listed)(listed),
            Seen::Back => return Ok(Some(Driven::Back)),
            Seen::Connect(address) => return Ok(Some(Driven::Connect(address))),
            Seen::Disconnect => return Ok(Some(Driven::Disconnect)),
            Seen::Closed => return Ok(Some(Driven::Closed)),
            Seen::Lost => return Ok(Some(Driven::Lost)),
            Seen::Visit { workspace, session } => {
                return Ok(Some(Driven::Visit { workspace, session }));
            }
            Seen::Moved(_) => {}
            Seen::Problem(problem) => return Err(problem),
            Seen::Quiet => {
                spoke(screen, viewer, driving.voice, Seen::Quiet)?;
                return Ok(None);
            }
            seen @ (Seen::Voice(_) | Seen::Spoken { .. }) => {
                spoke(screen, viewer, driving.voice, seen)?
            }
        }
    }
}

pub fn drive<W: Write + Send + 'static>(
    screen: &Screen<W>,
    viewer: &mut Viewer,
    size: &mut (usize, usize),
    driving: &mut Driving,
) -> Result<Driven, String> {
    loop {
        if let Some(driven) = heard(screen, viewer, driving)? {
            return Ok(driven);
        }
        let now = screen.lent_size();
        if now != *size {
            *size = now;
            screen.lent_write(CLEAR)?;
            viewer.size(now)?;
        }
        match screen.lent_input(KEY_WAIT) {
            Lent::Closed => return Ok(Driven::Left),
            Lent::Key(Key::Escape) if driving.escape_leaves => return Ok(Driven::Left),
            Lent::Key(Key::Eof) if driving.eof_leaves => return Ok(Driven::Left),
            Lent::Key(key) => {
                let data = encode(&key);
                if !data.is_empty() {
                    if let Some(echo) = &mut driving.echo {
                        screen.lent_write(&echo.typed(&data))?;
                    }
                    viewer.keys(&data)?;
                }
            }
            Lent::Idle => {}
        }
    }
}
