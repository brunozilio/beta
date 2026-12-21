use super::{Announced, Screen, lock};
use crate::voice::live::{Spoken, Switch};
use commands::voice::{Chosen, Place, Voice};
use remote::Seat;
use sdk::Show;
use sdk::ports::Browser;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{self, Sender};
use std::thread;
use words::tr;

#[derive(Default)]
pub struct Voiced(Mutex<Option<Sender<Spoken>>>);

impl Voiced {
    pub fn tap(&self, to: Option<Sender<Spoken>>) {
        *lock(&self.0) = to;
    }

    pub fn show(&self, event: &Show) {
        let message = match event {
            Show::Text(piece) => Spoken::Text((*piece).to_string()),
            Show::Call { .. } | Show::AgentStart { .. } => Spoken::Pause,
            _ => return,
        };
        self.send(message);
    }

    pub fn begin(&self) {
        self.send(Spoken::Begin);
    }

    fn send(&self, message: Spoken) {
        if let Some(to) = lock(&self.0).as_ref() {
            let _ = to.send(message);
        }
    }
}

pub struct Voices<'s, W: Write + Send + 'static> {
    screen: &'s Screen<W>,
    switch: Switch<'s>,
    relayed: Mutex<Option<u64>>,
}

impl<W: Write + Send + 'static> Voices<'_, W> {
    fn far(&self) -> Option<(u64, Seat)> {
        let phone = self.screen.holder()?;
        let seat = self.screen.mirrors.find(phone)?.seat?;
        seat.echoes.then_some((phone, seat))
    }

    fn relay(&self, phone: u64, name: &str) {
        let (to, from) = mpsc::channel::<Spoken>();
        self.screen.voiced.tap(Some(to));
        let remote = self.screen.remote.clone();
        thread::spawn(move || {
            for spoken in from {
                let (kind, text) = spoken.wire();
                remote.spoken_to(phone, kind, text);
            }
        });
        self.screen.remote.voice_to(phone, name);
        *lock(&self.relayed) = Some(phone);
    }
}

impl<W: Write + Send + 'static> Voice for Voices<'_, W> {
    fn on(&self) -> bool {
        let relayed = *lock(&self.relayed);
        let heard = relayed.is_some_and(|phone| self.screen.mirrors.find(phone).is_some());
        heard || self.switch.on()
    }

    fn start(&self, chosen: &Chosen) -> Result<(), String> {
        self.stop();
        match (chosen.runs, self.far()) {
            (Place::Here, Some((phone, seat))) if seat.speaks => {
                self.relay(phone, &chosen.name);
                Ok(())
            }
            (Place::Here, Some(_)) => Err(tr!(
                "the voice is not on the computer you connect from yet; run {} voice download there",
                sys::brand::name()
            )),
            (Place::Here, None) | (Place::Server, Some(_)) => self.switch.start(chosen),
            (Place::Server, None) => Err(tr!(
                "this terminal is not connected to a server; connect with /connect, or choose Voice runs on this computer in /config"
            )
            .to_string()),
        }
    }

    fn stop(&self) {
        if let Some(phone) = lock(&self.relayed).take() {
            self.screen.remote.voice_to(phone, "");
        }
        self.switch.stop();
    }
}

impl<W: Write + Send + 'static> Screen<W> {
    pub fn voice(&self, home: &str) -> Voices<'_, W> {
        let tap = Box::new(|to| self.voiced.tap(to));
        Voices {
            screen: self,
            switch: Switch::new(PathBuf::from(home), tap, self.ears()),
            relayed: Mutex::new(None),
        }
    }

    pub fn announced<'a>(&'a self, real: &'a dyn Browser) -> Announced<'a, W> {
        Announced { real, screen: self }
    }
}

#[cfg(test)]
mod tests;
