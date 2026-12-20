use super::{Announced, Screen, lock};
use crate::voice::live::{Spoken, Switch};
use sdk::Show;
use sdk::ports::Browser;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::Sender;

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

impl<W: Write + Send + 'static> Screen<W> {
    pub fn voice(&self, home: &str) -> Switch<'_> {
        let tap = Box::new(|to| self.voiced.tap(to));
        Switch::new(PathBuf::from(home), tap, self.ears())
    }

    pub fn announced<'a>(&'a self, real: &'a dyn Browser) -> Announced<'a, W> {
        Announced { real, screen: self }
    }
}
