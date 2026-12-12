mod draw;
mod transcript;

pub use draw::View;
pub use transcript::transcript;

use crate::keys::Key;
use crate::live::{Fed, Live};

const PAGE: usize = 10;
const STOP_KEY: &str = "x";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: String,
    pub command: String,
    pub state: String,
    pub running: bool,
    pub agent: bool,
}

pub trait Background: Send {
    fn jobs(&self) -> Vec<Job>;
    fn log(&self, id: &str) -> String;
    fn stop_job(&self, id: &str) -> Result<(), String>;
    fn stop_agent(&self, id: &str);
    fn tell_agent(&self, id: &str, text: &str);
    fn fed(&self) -> Vec<Fed>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    Shell(String),
    Agent(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Nothing,
    Close,
    Stop(Pick),
    View(usize),
}

#[derive(Debug, Default)]
pub struct Board {
    pub selected: usize,
    pub open: Option<String>,
    pub scroll: usize,
}

pub fn items(jobs: &[Job], live: &Live) -> Vec<Pick> {
    let shell = |job: &Job| Pick::Shell(job.id.clone());
    let running = |agent: bool| {
        jobs.iter()
            .filter(move |job| job.running && job.agent == agent)
            .map(shell)
    };
    let detached = live
        .runs()
        .iter()
        .filter(|run| run.running() && run.detached)
        .map(|run| Pick::Agent(run.serial));
    let ended_jobs = jobs.iter().filter(|job| !job.running).map(shell);
    let ended_runs = live
        .runs()
        .iter()
        .rev()
        .filter(|run| !run.running())
        .map(|run| Pick::Agent(run.serial));
    running(false)
        .chain(running(true))
        .chain(detached)
        .chain(ended_jobs)
        .chain(ended_runs)
        .collect()
}

impl Board {
    pub fn key(&mut self, key: &Key, items: &[Pick], most: usize) -> Act {
        let last = items.len().saturating_sub(1);
        self.selected = self.selected.min(last);
        let open = self.open.is_some();
        match (key, open) {
            (Key::Up, true) => self.scroll = (self.scroll + 1).min(most),
            (Key::PageUp, true) => self.scroll = (self.scroll + PAGE).min(most),
            (Key::Down, true) => self.scroll = self.scroll.saturating_sub(1),
            (Key::PageDown, true) => self.scroll = self.scroll.saturating_sub(PAGE),
            (Key::Up, false) => self.selected = self.selected.saturating_sub(1),
            (Key::Down, false) => self.selected = (self.selected + 1).min(last),
            (Key::Enter | Key::Right, false) => return self.open_at(self.selected, items),
            (Key::Left | Key::Escape, true) => self.open = None,
            (Key::Escape, false) => return Act::Close,
            (Key::Text(text), _) if text == STOP_KEY => {
                return self.current(items).map_or(Act::Nothing, Act::Stop);
            }
            _ => {}
        }
        Act::Nothing
    }

    pub fn open_at(&mut self, at: usize, items: &[Pick]) -> Act {
        match items.get(at) {
            Some(Pick::Agent(serial)) => Act::View(*serial),
            Some(Pick::Shell(id)) => {
                self.selected = at;
                self.open = Some(id.clone());
                self.scroll = 0;
                Act::Nothing
            }
            None => Act::Nothing,
        }
    }

    fn current(&self, items: &[Pick]) -> Option<Pick> {
        self.open
            .clone()
            .map(Pick::Shell)
            .or_else(|| items.get(self.selected).cloned())
    }
}

#[cfg(test)]
mod tests;
