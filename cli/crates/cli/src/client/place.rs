use crate::app::launcher;
use crate::screen::Screen;
use crate::watching::seat;
use remote::{Far, Seat, Viewer, process};
use std::io::Write;
use std::path::Path;
use std::time::Duration;
use ui::echo::Echo;

const HERE: Duration = Duration::from_secs(60);
const THERE: Duration = Duration::from_secs(30 * 60);

pub enum Place<'a> {
    Here(&'a Path),
    There(Far),
}

impl Place<'_> {
    pub fn connect(&self) -> Result<Viewer, String> {
        match self {
            Place::Here(home) => Ok(Viewer::connect(home)?.carrying(launcher::inherited())),
            Place::There(far) => Ok(far.connect(false)?.0),
        }
    }

    pub fn revive(&self) {
        if let Place::Here(home) = self {
            let _ = process::revive(home);
        }
    }

    pub fn patience(&self) -> Duration {
        match self {
            Place::Here(_) => HERE,
            Place::There(_) => THERE,
        }
    }

    pub fn far(&self) -> bool {
        matches!(self, Place::There(_))
    }

    pub fn echo(&self) -> Option<Echo> {
        self.far().then(Echo::default)
    }

    pub fn seat<W: Write + Send + 'static>(&self, screen: &Screen<W>) -> Seat {
        Seat {
            echoes: self.far(),
            ..seat(screen, true)
        }
    }

    pub fn continued(&self, session: &str) -> String {
        let name = sys::brand::name();
        match self {
            Place::Here(_) => format!("{name} --resume {session}"),
            Place::There(far) => {
                let identity = far.identity.as_ref();
                let identity = identity.map_or(String::new(), |path| format!("-i {path} "));
                format!("{name} on {identity}{} --resume {session}", far.destination)
            }
        }
    }
}

#[cfg(test)]
mod tests;
