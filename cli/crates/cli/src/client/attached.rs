use crate::app::launcher;
use crate::screen::Screen;
use crate::watching::{CLEAR, Driven, Driving, drive, seat};
use commands::Status;
use remote::process;
use remote::{Task, Viewer};
use std::io::Write;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};
use words::tr;

const PAUSE: Duration = Duration::from_millis(200);
const REVIVE_AFTER: Duration = Duration::from_secs(4);
const GIVE_UP: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Over,
    Left,
}

pub struct Attached<'a, W: Write + Send + 'static> {
    pub screen: &'a Screen<W>,
    pub home: &'a Path,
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
                Driven::Lost => self.found_again()?,
                Driven::Visit { workspace, session } => self.visit(&workspace, &session)?,
            }
        }
    }

    fn held(&mut self) -> Result<Driven, String> {
        let mut size = self.screen.lend()?;
        self.screen.lent_write(CLEAR)?;
        let seat = seat(self.screen, true);
        let opened = self.viewer.open(&self.session, size, &seat);
        let driven = opened.and_then(|()| {
            let mut driving = Driving {
                escape_leaves: false,
                eof_leaves: false,
                listed: &mut |_| {},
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
        if let Some(picked) = crate::fleet::pick(self.screen, self.home, &status)? {
            self.session = picked;
        }
        Ok(())
    }

    fn visit(&mut self, workspace: &str, session: &str) -> Result<(), String> {
        let live = Viewer::connect(self.home)?.sessions()?;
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

    fn found_again(&mut self) -> Result<(), String> {
        let start = Instant::now();
        while start.elapsed() < GIVE_UP {
            let viewer = Viewer::connect(self.home);
            let live = viewer.as_ref().map_or(Ok(Vec::new()), Viewer::sessions);
            let back = live.is_ok_and(|all| all.iter().any(|each| each.id == self.session));
            if let (Ok(viewer), true) = (viewer, back) {
                self.viewer = viewer.carrying(launcher::inherited());
                return Ok(());
            }
            if start.elapsed() > REVIVE_AFTER {
                let _ = process::revive(self.home);
            }
            thread::sleep(PAUSE);
        }
        Err(tr!(
            "lost the session; {} --resume {} continues it",
            sys::brand::name(),
            self.session
        ))
    }
}
