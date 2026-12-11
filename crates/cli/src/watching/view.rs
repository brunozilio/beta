use crate::screen::Screen;
use remote::{Listed, Seen, Viewer};
use sdk::{Block, Message, Role};
use std::io::Write;
use std::path::Path;
use std::time::Duration;
use ui::keys::{Key, encode};

const KEY_WAIT: Duration = Duration::from_millis(15);
pub const CLEAR: &str = "\x1b[2J";

pub struct Driving<'a> {
    pub escape_leaves: bool,
    pub listed: &'a mut dyn FnMut(Vec<Listed>),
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
        listed: &mut |_| {},
    };
    let driven = viewer
        .open(&session, size)
        .and_then(|()| drive(screen, &viewer, &mut size, &mut driving));
    screen.take_back()?;
    driven
}

pub fn drive<W: Write + Send + 'static>(
    screen: &Screen<W>,
    viewer: &Viewer,
    size: &mut (usize, usize),
    driving: &mut Driving,
) -> Result<(), String> {
    loop {
        loop {
            match viewer.next(Duration::ZERO) {
                Seen::Screen(data) => screen.lent_write(&data)?,
                Seen::Sessions(listed) => (driving.listed)(listed),
                Seen::Back | Seen::Closed => return Ok(()),
                Seen::Problem(problem) => return Err(problem),
                Seen::Quiet => break,
            }
        }
        let now = screen.lent_size();
        if now != *size {
            *size = now;
            screen.lent_write(CLEAR)?;
            viewer.size(now)?;
        }
        match screen.lent_key(KEY_WAIT) {
            Some(Key::Escape) if driving.escape_leaves => return Ok(()),
            Some(Key::Eof) => return Ok(()),
            Some(key) => {
                let data = encode(&key);
                if !data.is_empty() {
                    viewer.keys(&data)?;
                }
            }
            None => {}
        }
    }
}

pub fn replay<W: Write + Send + 'static>(
    screen: &Screen<W>,
    messages: &[Message],
) -> Result<(), String> {
    for message in messages {
        let asked = message.role == Role::User;
        for block in &message.blocks {
            match block {
                Block::Text(text) if asked => screen.echo(text)?,
                Block::Text(text) => screen.print(text)?,
                Block::ToolUse { name, .. } => screen.print(&format!("⏺ {name}"))?,
                _ => {}
            }
        }
    }
    Ok(())
}
