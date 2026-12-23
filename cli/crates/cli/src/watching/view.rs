use crate::client::{Hands, Pending};
use crate::mind::Lender;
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
    pub lender: Option<&'a Lender>,
    pub hands: Option<&'a Hands>,
}

fn listen(viewer: &mut Viewer, driving: &mut Driving, later: &mut Vec<Seen>) -> bool {
    let mut ended = false;
    loop {
        match viewer.next(Duration::ZERO) {
            Seen::Quiet => break,
            Seen::Ask(asked) => driving.lender.iter().for_each(|by| by.ask(asked.clone())),
            Seen::Unask(id) => driving.lender.iter().for_each(|by| by.unask(id)),
            seen => {
                ended = matches!(seen, Seen::Closed | Seen::Lost | Seen::Problem(_));
                later.push(seen);
                if ended {
                    break;
                }
            }
        }
    }
    for answer in driving.lender.map(Lender::answers).unwrap_or_default() {
        if let Err(problem) = viewer.answer(&answer) {
            later.push(Seen::Problem(problem));
            return true;
        }
    }
    ended
}

fn consent<W: Write + Send + 'static>(
    screen: &Screen<W>,
    viewer: &mut Viewer,
    driving: &mut Driving,
    pending: Pending,
) -> Result<Option<Driven>, String> {
    screen.take_back()?;
    let asked = &pending.asked;
    let mut later = Vec::new();
    let picked = screen.consented(&asked.title, &asked.body, &asked.choices, &mut || {
        listen(viewer, driving, &mut later) || pending.withdrawn()
    });
    screen.lend()?;
    pending.answer(picked?);
    screen.lent_write(CLEAR)?;
    for seen in later {
        if let Some(driven) = took(screen, viewer, driving, seen)? {
            return Ok(Some(driven));
        }
    }
    Ok(None)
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
        thinks: false,
        computes: false,
        browses: false,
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
        lender: None,
        hands: None,
    };
    let driven = viewer
        .open(&session, size, &seat(screen, false))
        .and_then(|()| drive(screen, &mut viewer, &mut size, &mut driving));
    screen.take_back()?;
    driven.map(|_| ())
}

fn aside<W: Write + Send + 'static>(
    screen: &Screen<W>,
    viewer: &Viewer,
    driving: &Driving,
    seen: Seen,
) -> Result<(), String> {
    match (seen, driving.voice, driving.lender) {
        (Seen::Voice(name), Some(voice), _) => {
            if let Err(problem) = voice.turn(&name) {
                let (_, rows) = screen.lent_size();
                let told = words::translate(&problem);
                screen.lent_write(&format!("\x1b[{rows};1H\x1b[0m\x1b[2K  {told}"))?;
            }
        }
        (Seen::Spoken { kind, text }, Some(voice), _) => voice.speak(&kind, &text),
        (Seen::Ask(asked), _, Some(lender)) => lender.ask(asked),
        (Seen::Unask(id), _, Some(lender)) => lender.unask(id),
        _ => {}
    }
    for said in driving.voice.map(Relay::heard).unwrap_or_default() {
        viewer.say(viewer.session(), &said)?;
    }
    for answer in driving.lender.map(Lender::answers).unwrap_or_default() {
        viewer.answer(&answer)?;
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
            Seen::Quiet => {
                aside(screen, viewer, driving, Seen::Quiet)?;
                return Ok(None);
            }
            seen => {
                if let Some(driven) = took(screen, viewer, driving, seen)? {
                    return Ok(Some(driven));
                }
            }
        }
    }
}

fn took<W: Write + Send + 'static>(
    screen: &Screen<W>,
    viewer: &mut Viewer,
    driving: &mut Driving,
    seen: Seen,
) -> Result<Option<Driven>, String> {
    match seen {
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
        Seen::Moved(_) | Seen::Quiet => {}
        Seen::Problem(problem) => return Err(problem),
        seen @ (Seen::Voice(_) | Seen::Spoken { .. } | Seen::Ask(_) | Seen::Unask(_)) => {
            aside(screen, viewer, driving, seen)?
        }
    }
    Ok(None)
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
        if let Some(pending) = driving.hands.and_then(Hands::pending) {
            if let Some(driven) = consent(screen, viewer, driving, pending)? {
                return Ok(driven);
            }
            *size = (0, 0);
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
