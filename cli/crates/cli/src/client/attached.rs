use super::Hands;
use super::cloud::{self, ENDED, Reached};
use super::place::{Place, begun, resumed};
use crate::app::{desktop, farewell};
use crate::mind::Lender;
use crate::screen::Screen;
use crate::voice::live::{Relay, present};
use crate::watching::{CLEAR, Driven, Driving, drive};
use commands::views::cloud::address as checked;
use commands::{Console as _, Status};
use remote::{Task, Viewer};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};
use ui::keys::Key;
use ui::terminal::Lent;
use words::tr;

const REVIVE_AFTER: Duration = Duration::from_secs(4);

fn turned((session, hands): (&mut String, &mut Option<Hands>), to: String) {
    if *session != to {
        *hands = None;
        *session = to;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Over,
    Left,
    Disconnected(String),
}

pub struct Attached<'a, W: Write + Send + 'static> {
    pub screen: &'a Screen<W>,
    pub home: &'a str,
    pub place: Place<'a>,
    pub viewer: Viewer,
    pub session: String,
    pub root: String,
    pub voice: Option<Relay>,
    pub lender: Option<Lender>,
    pub hands: Option<Hands>,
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
                Driven::Connect(address) => self.connect(&address)?,
                Driven::Disconnect => {
                    let left = self.disconnect()?;
                    if self.place.far() {
                        return Ok(Ended::Disconnected(left));
                    }
                }
                Driven::Visit { workspace, session } => self.visit(&workspace, &session)?,
            }
        }
    }

    fn held(&mut self) -> Result<Driven, String> {
        let mut size = self.screen.lend()?;
        self.screen.lent_write(CLEAR)?;
        let home = Path::new(self.home);
        if self.place.far() && self.voice.is_none() {
            self.voice = Some(Relay::new(home.to_path_buf()));
            crate::mind::begin(home);
        }
        if self.hands.is_none() {
            let hands = Hands::default();
            let lender = Lender::default().computing(hands.computing());
            self.lender = Some(match self.place.far() {
                true => lender.browsing(hands.browsing(home)),
                false => lender,
            });
            self.hands = Some(hands);
        }
        let browses = browser::relayed::ready(&browser::Home::own(home));
        let seat = self.place.seat(
            self.screen,
            (present(home), crate::mind::present(home)),
            (desktop::present(), browses),
        );
        let opened = self.viewer.open(&self.session, size, &seat);
        let driven = opened.and_then(|()| {
            let mut driving = Driving {
                escape_leaves: false,
                eof_leaves: false,
                listed: &mut |_| {},
                echo: self.place.echo(),
                voice: self.voice.as_ref(),
                lender: self.lender.as_ref(),
                hands: self.hands.as_ref(),
            };
            drive(self.screen, &mut self.viewer, &mut size, &mut driving)
        });
        self.lender.iter_mut().for_each(Lender::halt);
        self.hands.iter().for_each(Hands::let_go);
        let session = self.viewer.session().to_string();
        self.turned(session);
        driven
    }

    fn told(&self, title: &str, text: &str) -> Result<(), String> {
        let back = tr!("Back");
        self.screen.choose(title, &[text], &[back]).map(|_| ())
    }

    fn connect(&mut self, address: &str) -> Result<(), String> {
        self.viewer.close()?;
        self.screen.take_back()?;
        let title = tr!("Connect to {}", address);
        match checked(address).and_then(|address| self.moved(&address)) {
            Ok(()) => Ok(()),
            Err(problem) => self.told(&title, &words::translate(&problem)),
        }
    }

    fn moved(&mut self, address: &str) -> Result<(), String> {
        let Some(Reached { cloud, linked }) = cloud::reach(self.screen, self.home, address)? else {
            return Ok(());
        };
        self.session = begun(&linked.viewer, &linked.root, "")?;
        self.viewer = linked.viewer;
        self.root = linked.root;
        self.place = Place::Cloud(cloud, linked.link);
        self.hands = None;
        Ok(())
    }

    fn disconnect(&mut self) -> Result<String, String> {
        let said = cloud::said(cloud::forgotten(self.home)?);
        if !self.place.far() {
            self.viewer.close()?;
            self.screen.take_back()?;
            self.told(tr!("Server"), &said)?;
        }
        Ok(said)
    }

    fn listed(&mut self) -> Result<(), String> {
        self.viewer.close()?;
        let status = Status {
            session: self.session.clone(),
            workspace: self.root.clone(),
            ..Status::default()
        };
        if let Some(picked) = crate::fleet::pick(self.screen, self.place.connect()?, &status)? {
            self.turned(picked);
        }
        Ok(())
    }

    fn visit(&mut self, workspace: &str, session: &str) -> Result<(), String> {
        let live = self.place.connect()?.sessions()?;
        if live.iter().any(|each| each.id == session) {
            self.turned(session.to_string());
            return Ok(());
        }
        self.viewer.start(&Task {
            workspace,
            resume: session,
            prompt: "",
            held: true,
        })?;
        let started = self.viewer.started()?;
        self.turned(started);
        Ok(())
    }

    fn turned(&mut self, session: String) {
        turned((&mut self.session, &mut self.hands), session);
    }

    fn found_again(&mut self) -> Result<bool, String> {
        let (_, rows) = self.screen.lent_size();
        let told = tr!("Connection lost; trying again. ctrl+c leaves the session working.");
        self.screen
            .lent_write(&format!("\x1b[{rows};1H\x1b[0m\x1b[2K  {told}"))?;
        let start = Instant::now();
        let mut answered: Option<Instant> = None;
        while start.elapsed() < self.place.patience() {
            let viewer = self.place.again();
            if let Some(ended) = viewer.as_ref().err().filter(|each| *each == ENDED) {
                return Err(ended.clone());
            }
            if let Ok(viewer) = viewer
                && let Ok(live) = viewer.sessions()
            {
                let since = answered.get_or_insert_with(Instant::now).elapsed();
                let back = live.iter().any(|each| each.id == self.session);
                if !back && self.place.gone(since) {
                    let session = resumed(&viewer, &self.root, &self.session)?;
                    self.turned(session);
                }
                if back || self.place.gone(since) {
                    self.viewer = viewer;
                    return Ok(true);
                }
            } else {
                answered = None;
            }
            if start.elapsed() > REVIVE_AFTER {
                self.place.revive();
            }
            if let Lent::Closed | Lent::Key(Key::Interrupt) =
                self.screen.lent_input(self.place.pause())
            {
                return Ok(false);
            }
        }
        Err(tr!(
            "lost the session; {} continues it",
            self.place.continued(&self.session)
        ))
    }
}

pub fn finished<W: Write + Send + 'static>(attached: &Attached<W>, ended: Ended) {
    let theme = attached.screen.lent_theme();
    let shown = match ended {
        Ended::Over => farewell::left(&theme, &attached.place.continued(&attached.session)),
        Ended::Disconnected(said) => farewell::said(&theme, &said),
        Ended::Left => return,
    };
    attached.screen.farewell(shown);
}

#[cfg(test)]
mod tests;
