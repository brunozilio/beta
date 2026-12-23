pub mod asked;
mod attached;
mod begun;
mod cloud;
mod hands;
mod place;

pub use begun::begun;
pub use hands::{Hands, Pending};

use crate::app::{farewell, front, launcher, machine, trust, workspace};
use crate::screen::Screen;
use attached::{Attached, Ended, finished};
use builtin::store::JsonFiles;
use place::Place;
use remote::process;
use remote::{Task, Viewer};
use std::path::Path;
use ui::terminal::Out;
use words::tr;

const RESUME: &str = "/resume";

pub enum Ran {
    Done,
    Alone(Vec<String>),
}

fn viewer(home: &Path) -> Result<Viewer, String> {
    process::ensure(home)?;
    Ok(Viewer::connect(home)?.carrying(launcher::inherited()))
}

fn opened(viewer: &Viewer, store: &JsonFiles, root: &str) -> Result<String, String> {
    let asked = farewell::asked();
    let resume = asked.as_deref().unwrap_or_default().trim();
    if !resume.is_empty() {
        let live = viewer.sessions()?;
        if live.iter().any(|each| each.id == resume) {
            return Ok(resume.to_string());
        }
        store.load(resume)?;
    }
    viewer.start(&Task {
        workspace: root,
        resume,
        prompt: match asked.is_some() && resume.is_empty() {
            true => RESUME,
            false => "",
        },
        held: true,
    })?;
    viewer.started()
}

fn farewell(screen: &Screen<Out>, store: &JsonFiles, session: &str) {
    let theme = screen.lent_theme();
    let messages = store.load(session).unwrap_or_default();
    let shown = match messages.is_empty() {
        true => farewell::ended(&theme),
        false => farewell::card(&theme, &store.heading(session, &messages), session),
    };
    screen.farewell(shown);
}

pub fn run(home: &str) -> Result<Ran, String> {
    let store = machine::kept(home);
    machine::speak(&store);
    let path = Path::new(home);
    local::private_folder(path)?;
    let root = workspace::current()?;
    let viewer = match viewer(path) {
        Ok(viewer) => viewer,
        Err(problem) => {
            return Ok(Ran::Alone(vec![tr!(
                "this session runs in this terminal alone: {}",
                words::translate(&problem)
            )]));
        }
    };
    let ui = front::opened();
    trust::decided(&ui, &store, (home, &root), true)?;
    let session = opened(&viewer, &store, &root)?;
    let screen = Screen::new(ui);
    let mut attached = Attached {
        screen: &screen,
        home,
        place: Place::Here(path),
        viewer,
        session,
        root,
        voice: None,
        lender: None,
        hands: None,
    };
    let ended = attached.run();
    match ended? {
        Ended::Over if !attached.place.far() => farewell(&screen, &store, &attached.session),
        ended => finished(&attached, ended),
    }
    Ok(Ran::Done)
}
