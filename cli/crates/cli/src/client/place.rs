use super::cloud::Cloud;
use crate::app::launcher;
use crate::screen::Screen;
use crate::watching::seat;
use remote::{Seat, Task, Viewer, process};
use std::io::Write;
use std::path::Path;
use std::time::Duration;
use ui::echo::Echo;

const HERE: Duration = Duration::from_secs(60);
const THERE: Duration = Duration::from_secs(30 * 60);
const PAUSE_HERE: Duration = Duration::from_millis(200);
const PAUSE_THERE: Duration = Duration::from_secs(1);
const GONE_AFTER: Duration = Duration::from_secs(8);

pub fn begun(viewer: &Viewer, root: &str, resume: &str) -> Result<String, String> {
    let live = viewer.sessions()?;
    if live.iter().any(|each| each.id == resume) {
        return Ok(resume.to_string());
    }
    started(viewer, root, resume)
}

pub fn resumed(viewer: &Viewer, root: &str, session: &str) -> Result<String, String> {
    started(viewer, root, session).or_else(|_| started(viewer, root, ""))
}

fn started(viewer: &Viewer, root: &str, resume: &str) -> Result<String, String> {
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
    Cloud(Cloud, String),
}

impl Place<'_> {
    pub fn connect(&self) -> Result<Viewer, String> {
        match self {
            Place::Here(home) => Ok(Viewer::connect(home)?.carrying(launcher::inherited())),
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
            Place::Cloud(..) => THERE,
        }
    }

    pub fn pause(&self) -> Duration {
        match self {
            Place::Here(_) => PAUSE_HERE,
            Place::Cloud(..) => PAUSE_THERE,
        }
    }

    pub fn gone(&self, answering: Duration) -> bool {
        self.far() && answering >= GONE_AFTER
    }

    pub fn far(&self) -> bool {
        matches!(self, Place::Cloud(..))
    }

    pub fn echo(&self) -> Option<Echo> {
        self.far().then(Echo::default)
    }

    pub fn seat<W: Write + Send + 'static>(
        &self,
        screen: &Screen<W>,
        (speaks, thinks): (bool, bool),
        (computes, browses): (bool, bool),
    ) -> Seat {
        Seat {
            computes,
            browses: self.far() && browses,
            echoes: self.far(),
            speaks: self.far() && speaks,
            thinks: self.far() && thinks,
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
        }
    }
}

#[cfg(test)]
mod tests;
