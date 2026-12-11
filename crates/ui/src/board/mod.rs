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
mod tests {
    use super::*;

    fn picks() -> Vec<Pick> {
        vec![Pick::Shell("job-1".to_string()), Pick::Agent(1)]
    }

    fn job(id: &str, running: bool, agent: bool) -> Job {
        Job {
            id: id.to_string(),
            command: id.to_string(),
            state: String::new(),
            running,
            agent,
        }
    }

    #[test]
    fn the_arrows_move_the_selection_and_enter_opens_a_shell_or_views_an_agent() {
        let mut board = Board::default();
        assert_eq!(board.key(&Key::Up, &picks(), 0), Act::Nothing);
        assert_eq!(board.key(&Key::Enter, &picks(), 0), Act::Nothing);
        assert_eq!(board.open, Some("job-1".to_string()));
        board.key(&Key::Escape, &picks(), 0);
        board.key(&Key::Down, &picks(), 0);
        board.key(&Key::Down, &picks(), 0);
        assert_eq!(board.selected, 1);
        assert_eq!(board.key(&Key::Enter, &picks(), 0), Act::View(1));
        assert_eq!(board.open, None);
    }

    #[test]
    fn inside_a_shell_the_arrows_scroll_and_escape_goes_back_while_left_never_leaves_the_list() {
        let mut board = Board::default();
        board.open_at(0, &picks());
        board.key(&Key::PageUp, &picks(), 4);
        assert_eq!(board.scroll, 4);
        board.key(&Key::Down, &picks(), 4);
        assert_eq!(board.scroll, 3);
        assert_eq!(board.key(&Key::Escape, &picks(), 4), Act::Nothing);
        assert_eq!(board.open, None);
        assert_eq!(board.key(&Key::Left, &picks(), 4), Act::Nothing);
        assert_eq!(board.key(&Key::Escape, &picks(), 4), Act::Close);
    }

    #[test]
    fn x_stops_the_open_shell_or_else_the_selected_item() {
        let mut board = Board::default();
        let stop = Key::Text("x".to_string());
        board.selected = 1;
        assert_eq!(board.key(&stop, &picks(), 0), Act::Stop(Pick::Agent(1)));
        board.open_at(0, &picks());
        board.selected = 1;
        assert_eq!(
            board.key(&stop, &picks(), 0),
            Act::Stop(Pick::Shell("job-1".to_string()))
        );
        assert_eq!(Board::default().key(&stop, &[], 0), Act::Nothing);
    }

    #[test]
    fn running_shells_come_first_then_background_agents_then_what_ended_newest_agent_first() {
        let mut live = Live::default();
        live.start("one", "explore", "one", "");
        live.start("two", "explore", "two", "");
        live.start("three", "explore", "three", "");
        live.settle();
        live.start("four", "explore", "four", "");
        let jobs = [
            job("agent-run", true, true),
            job("old", false, false),
            job("server", true, false),
        ];
        assert_eq!(
            items(&jobs, &live),
            [
                Pick::Shell("server".to_string()),
                Pick::Shell("agent-run".to_string()),
                Pick::Shell("old".to_string()),
                Pick::Agent(3),
                Pick::Agent(2),
                Pick::Agent(1)
            ]
        );
    }
}
