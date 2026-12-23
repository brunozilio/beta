mod rows;

use crate::app::{Phone, Repl};
use crate::screen::Screen;
use crate::watching::{CLEAR, Driving, RUN_IDLE, drive, seat};
use commands::{App, Status};
use remote::{Listed, Seen, Task, Viewer};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ui::fleet::{Act, Fleet, Row, View};
use ui::terminal::Out;
use words::tr;

const KEY_WAIT: Duration = Duration::from_millis(40);
const FRAME: Duration = Duration::from_millis(120);

pub fn join<W: Write + Send + 'static>(phone: &Phone<W>, app: &App) -> Option<String> {
    let status = commands::views::remote::status(app);
    let joined = phone.keep(status);
    joined
        .err()
        .map(|problem| tr!("The sessions list (←) is off: {}", problem))
}

pub fn tasked(repl: &mut Repl<'_, Out>) -> Result<(), String> {
    let Ok(task) = std::env::var(remote::process::prompt()) else {
        return Ok(());
    };
    repl.leave_idle = Some(RUN_IDLE);
    repl.screen.echo(&task)?;
    repl.line(&task)
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

struct Board<'a, W: Write + Send + 'static> {
    screen: &'a Screen<W>,
    viewer: Viewer,
    current: &'a Status,
    moved: &'a str,
    listed: Vec<Listed>,
    fleet: Fleet,
    size: (usize, usize),
    tick: usize,
    picks: bool,
    picked: Option<String>,
}

pub fn show<W: Write + Send + 'static>(
    screen: &Screen<W>,
    home: &Path,
    current: &Status,
    moved: &str,
) -> Result<(), String> {
    let viewer = Viewer::connect(home)?.carrying(crate::app::launcher::inherited());
    let shown = listed(screen, viewer, (current, moved), false).map(|_| ());
    screen.take_back()?;
    shown
}

pub fn pick<W: Write + Send + 'static>(
    screen: &Screen<W>,
    viewer: Viewer,
    current: &Status,
) -> Result<Option<String>, String> {
    listed(screen, viewer, (current, ""), true)
}

fn listed<W: Write + Send + 'static>(
    screen: &Screen<W>,
    viewer: Viewer,
    (current, moved): (&Status, &str),
    picks: bool,
) -> Result<Option<String>, String> {
    let listed = viewer.everything()?;
    let size = screen.lend()?;
    let mut board = Board {
        screen,
        viewer,
        current,
        moved,
        listed,
        fleet: Fleet {
            selected: Some(if moved.is_empty() {
                current.session.clone()
            } else {
                moved.to_string()
            }),
            ..Fleet::default()
        },
        size,
        tick: 0,
        picks,
        picked: None,
    };
    board.run()?;
    Ok(board.picked)
}

impl<W: Write + Send + 'static> Board<'_, W> {
    fn rows(&self) -> Vec<Row> {
        rows::rows(&self.listed, &self.current.session, now())
    }

    fn draw(&mut self) -> Result<(), String> {
        let (columns, rows) = self.screen.lent_room();
        let theme = self.screen.lent_theme();
        let view = View {
            theme: &theme,
            columns,
            rows,
            tick: self.tick,
        };
        let (frame, cursor) = self.fleet.frame(&view, &self.rows());
        self.screen.lent_draw(&frame, cursor)
    }

    fn heard(&mut self) -> Result<(), String> {
        loop {
            match self.viewer.next(Duration::ZERO) {
                Seen::Sessions(listed) => self.listed = listed,
                Seen::Problem(problem) => {
                    self.fleet.flash = Some(words::translate(&problem));
                }
                Seen::Closed | Seen::Lost => {
                    return Err(tr!("the background service stopped").to_string());
                }
                Seen::Quiet => return Ok(()),
                Seen::Screen(_)
                | Seen::Connect(_)
                | Seen::Disconnect
                | Seen::Back
                | Seen::Visit { .. }
                | Seen::Moved(_)
                | Seen::Voice(_)
                | Seen::Spoken { .. }
                | Seen::Ask(_)
                | Seen::Unask(_) => {}
            }
        }
    }

    fn run(&mut self) -> Result<(), String> {
        let mut drawn = Instant::now();
        self.draw()?;
        loop {
            self.heard()?;
            if drawn.elapsed() >= FRAME {
                self.tick += 1;
                self.draw()?;
                drawn = Instant::now();
            }
            let Some(key) = self.screen.lent_key(KEY_WAIT) else {
                continue;
            };
            let act = match self.fleet.key(&key, &self.rows()) {
                Act::Back if self.returns() => Act::Open(self.moved.to_string()),
                Act::Back | Act::Close => return Ok(()),
                act => act,
            };
            if let Err(problem) = self.act(act) {
                self.fleet.flash = Some(words::translate(&problem));
            }
            if self.picked.is_some() {
                return Ok(());
            }
            self.draw()?;
        }
    }

    fn returns(&self) -> bool {
        let live = |each: &Listed| each.id == self.moved && !each.ended;
        !self.moved.is_empty() && self.listed.iter().any(live)
    }

    fn find(&self, id: &str) -> Result<Listed, String> {
        let found = self.listed.iter().find(|each| each.id == id);
        found
            .cloned()
            .ok_or_else(|| tr!("That session is gone; pick another one.").to_string())
    }

    fn act(&mut self, act: Act) -> Result<(), String> {
        match act {
            Act::Open(id) => self.open(&id),
            Act::Start(task) => {
                self.viewer.start(&Task {
                    workspace: &self.current.workspace,
                    resume: "",
                    prompt: &task,
                    held: false,
                })?;
                self.fleet.flash =
                    Some(tr!("Starting a new session in the background").to_string());
                Ok(())
            }
            Act::Reply { id, text } => self.reply(&id, &text),
            Act::Remove(id) => self.remove(&id),
            Act::Nothing | Act::Close | Act::Back => Ok(()),
        }
    }

    fn reply(&mut self, id: &str, text: &str) -> Result<(), String> {
        let listed = self.find(id)?;
        if listed.ended {
            self.viewer.start(&Task {
                workspace: &listed.workspace,
                resume: id,
                prompt: text,
                held: false,
            })?;
        } else {
            self.viewer.say(id, text)?;
        }
        self.fleet.flash = Some(tr!("Sent to {}", self.title(&listed)));
        Ok(())
    }

    fn title(&self, listed: &Listed) -> String {
        let rows = self.rows();
        let row = rows.iter().find(|row| row.id == listed.id);
        row.map_or_else(|| listed.id.clone(), |row| row.title.clone())
    }

    fn remove(&mut self, id: &str) -> Result<(), String> {
        let listed = self.find(id)?;
        let title = self.title(&listed);
        if listed.ended {
            self.viewer.forget(id)?;
            self.fleet.flash = Some(tr!("Removed {}", title));
        } else if id == self.current.session {
            self.fleet.flash =
                Some(tr!("This is the session you are in; leave it with ctrl+c.").to_string());
        } else if listed.origin == "phone" && !listed.held {
            self.viewer.end(id)?;
            self.fleet.flash = Some(tr!("Stopped {}", title));
        } else {
            self.fleet.flash = Some(tr!("{} runs in another terminal; close it there", title));
        }
        Ok(())
    }

    fn open(&mut self, id: &str) -> Result<(), String> {
        let listed = self.find(id)?;
        let session = if listed.ended {
            self.viewer.start(&Task {
                workspace: &listed.workspace,
                resume: id,
                prompt: "",
                held: self.picks,
            })?;
            self.viewer.started()?
        } else {
            id.to_string()
        };
        if self.picks {
            self.picked = Some(session);
            return Ok(());
        }
        self.size = self.screen.lent_size();
        self.screen.lent_write(CLEAR)?;
        self.viewer
            .open(&session, self.size, &seat(self.screen, false))?;
        let mut latest = None;
        let mut driving = Driving {
            escape_leaves: false,
            eof_leaves: true,
            listed: &mut |listed| latest = Some(listed),
            echo: None,
            voice: None,
            lender: None,
            hands: None,
        };
        let driven = drive(self.screen, &mut self.viewer, &mut self.size, &mut driving);
        self.viewer.close()?;
        if let Some(listed) = latest {
            self.listed = listed;
        }
        self.screen.lend()?;
        driven.map(|_| ())
    }
}
