use super::cloud::Cloud;
use crate::app::launcher;
use crate::screen::Screen;
use crate::watching::seat;
use remote::{Far, Seat, Task, Viewer, process};
use std::io::Write;
use std::path::Path;
use std::time::Duration;
use ui::echo::Echo;

const HERE: Duration = Duration::from_secs(60);
const THERE: Duration = Duration::from_secs(30 * 60);

pub fn begun(viewer: &Viewer, root: &str, resume: &str) -> Result<String, String> {
    let live = viewer.sessions()?;
    if live.iter().any(|each| each.id == resume) {
        return Ok(resume.to_string());
    }
    viewer.start(&Task {
        workspace: root,
        resume,
        prompt: "",
        held: true,
    })?;
    viewer.started()
}

pub enum Place<'a> {
    Here(&'a Path),
    There(Far),
    Cloud(Cloud, String),
}

impl Place<'_> {
    pub fn connect(&self) -> Result<Viewer, String> {
        match self {
            Place::Here(home) => Ok(Viewer::connect(home)?.carrying(launcher::inherited())),
            Place::There(far) => Ok(far.connect(false)?.0),
            Place::Cloud(cloud, _) => Ok(cloud.connect("")?.viewer),
        }
    }

    pub fn again(&mut self) -> Result<Viewer, String> {
        let Place::Cloud(cloud, link) = self else {
            return self.connect();
        };
        let linked = cloud.connect(link)?;
        *link = linked.link;
        Ok(linked.viewer)
    }

    pub fn revive(&self) {
        if let Place::Here(home) = self {
            let _ = process::revive(home);
        }
    }

    pub fn patience(&self) -> Duration {
        match self {
            Place::Here(_) => HERE,
            Place::There(_) | Place::Cloud(..) => THERE,
        }
    }

    pub fn far(&self) -> bool {
        !matches!(self, Place::Here(_))
    }

    pub fn clouded(&self) -> bool {
        matches!(self, Place::Cloud(..))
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
            Place::Cloud(cloud, _) => {
                format!("{name} connect {} --resume {session}", cloud.address)
            }
            Place::There(far) => {
                let identity = far.identity.as_ref();
                let identity = identity.map_or(String::new(), |path| format!("-i {path} "));
                format!(
                    "{name} connect {identity}{} --resume {session}",
                    far.destination
                )
            }
        }
    }
}

#[cfg(test)]
mod tests;
