use super::place::Place;
use crate::screen::Screen;
use crate::watching::{CLEAR, Driven, Driving, drive};
use commands::Status;
use remote::{Task, Viewer};
use std::io::Write;
use std::time::{Duration, Instant};
use ui::keys::Key;
use ui::terminal::Lent;
use words::tr;

const PAUSE: Duration = Duration::from_millis(200);
const REVIVE_AFTER: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Over,
    Left,
}

pub struct Attached<'a, W: Write + Send + 'static> {
    pub screen: &'a Screen<W>,
    pub place: Place<'a>,
    pub viewer: Viewer,
    pub session: String,
    pub root: String,
}

impl<W: Write + Send + 'static> Attached<'_, W> {
    pub fn run(&mut self) -> Result<Ended, String> {
        loop {
            match self.held()? {
                Driven::Closed => return Ok(Ended::Over),
                Driven::Left => return Ok(Ended::Left),
                Driven::Back => self.listed()?,
                Driven::Lost if !self.found_again()? => return Ok(Ended::Left),
                Driven::Lost => {}
                Driven::Visit { workspace, session } => self.visit(&workspace, &session)?,
            }
        }
    }

    fn held(&mut self) -> Result<Driven, String> {
        let mut size = self.screen.lend()?;
        self.screen.lent_write(CLEAR)?;
        let seat = self.place.seat(self.screen);
        let opened = self.viewer.open(&self.session, size, &seat);
        let driven = opened.and_then(|()| {
            let mut driving = Driving {
                escape_leaves: false,
                eof_leaves: false,
                listed: &mut |_| {},
                echo: self.place.echo(),
            };
            drive(self.screen, &mut self.viewer, &mut size, &mut driving)
        });
        self.session = self.viewer.session().to_string();
        driven
    }

    fn listed(&mut self) -> Result<(), String> {
        self.viewer.close()?;
        let status = Status {
            session: self.session.clone(),
            workspace: self.root.clone(),
            ..Status::default()
        };
        if let Some(picked) = crate::fleet::pick(self.screen, self.place.connect()?, &status)? {
            self.session = picked;
        }
        Ok(())
    }

    fn visit(&mut self, workspace: &str, session: &str) -> Result<(), String> {
        let live = self.place.connect()?.sessions()?;
        if live.iter().any(|each| each.id == session) {
            self.session = session.to_string();
            return Ok(());
        }
        self.viewer.start(&Task {
            workspace,
            resume: session,
            prompt: "",
            held: true,
        })?;
        self.session = self.viewer.started()?;
        Ok(())
    }

    fn found_again(&mut self) -> Result<bool, String> {
        let (_, rows) = self.screen.lent_size();
        let told = tr!("Connection lost; trying again. ctrl+c leaves the session working.");
        self.screen
            .lent_write(&format!("\x1b[{rows};1H\x1b[0m\x1b[2K  {told}"))?;
        let start = Instant::now();
        while start.elapsed() < self.place.patience() {
            let viewer = self.place.connect();
            let live = viewer.as_ref().map_or(Ok(Vec::new()), Viewer::sessions);
            let back = live.is_ok_and(|all| all.iter().any(|each| each.id == self.session));
            if let (Ok(viewer), true) = (viewer, back) {
                self.viewer = viewer;
                return Ok(true);
            }
            if start.elapsed() > REVIVE_AFTER {
                self.place.revive();
            }
            if let Lent::Closed | Lent::Key(Key::Interrupt) = self.screen.lent_input(PAUSE) {
                return Ok(false);
            }
        }
        Err(tr!(
            "lost the session; {} continues it",
            self.place.continued(&self.session)
        ))
    }
}
