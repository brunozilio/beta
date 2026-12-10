mod draw;

pub use draw::View;

use crate::keys::Key;
use crate::live::Live;

const PAGE: usize = 10;
const STOP_KEY: &str = "x";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: String,
    pub command: String,
    pub state: String,
    pub running: bool,
}

pub trait Background: Send {
    fn jobs(&self) -> Vec<Job>;
    fn log(&self, id: &str) -> String;
    fn stop_job(&self, id: &str) -> Result<(), String>;
    fn stop_agent(&self, id: &str);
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
}

#[derive(Debug, Default)]
pub struct Board {
    pub selected: usize,
    pub open: Option<Pick>,
    pub scroll: usize,
}

pub fn items(jobs: &[Job], live: &Live) -> Vec<Pick> {
    let shells = jobs.iter().map(|job| Pick::Shell(job.id.clone()));
    let agents = live.runs().iter().rev().map(|run| Pick::Agent(run.serial));
    shells.chain(agents).collect()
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
            (Key::Enter | Key::Right, false) => self.open_at(self.selected, items),
            (Key::Left | Key::Escape, true) => self.open = None,
            (Key::Left | Key::Escape, false) => return Act::Close,
            (Key::Text(text), _) if text == STOP_KEY => {
                return self.current(items).map_or(Act::Nothing, Act::Stop);
            }
            _ => {}
        }
        Act::Nothing
    }

    pub fn open_at(&mut self, at: usize, items: &[Pick]) {
        if let Some(pick) = items.get(at) {
            self.selected = at;
            self.open = Some(pick.clone());
            self.scroll = 0;
        }
    }

    fn current(&self, items: &[Pick]) -> Option<Pick> {
        self.open
            .clone()
            .or_else(|| items.get(self.selected).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picks() -> Vec<Pick> {
        vec![Pick::Shell("job-1".to_string()), Pick::Agent(1)]
    }

    #[test]
    fn the_arrows_move_the_selection_within_the_list_and_enter_opens_it() {
        let mut board = Board::default();
        assert_eq!(board.key(&Key::Up, &picks(), 0), Act::Nothing);
        board.key(&Key::Down, &picks(), 0);
        board.key(&Key::Down, &picks(), 0);
        assert_eq!(board.selected, 1);
        board.key(&Key::Enter, &picks(), 0);
        assert_eq!(board.open, Some(Pick::Agent(1)));
    }

    #[test]
    fn inside_an_item_the_arrows_scroll_up_to_the_top_and_escape_goes_back_then_closes() {
        let mut board = Board::default();
        board.open_at(0, &picks());
        board.key(&Key::PageUp, &picks(), 4);
        assert_eq!(board.scroll, 4);
        board.key(&Key::Down, &picks(), 4);
        assert_eq!(board.scroll, 3);
        assert_eq!(board.key(&Key::Escape, &picks(), 4), Act::Nothing);
        assert_eq!(board.open, None);
        assert_eq!(board.key(&Key::Left, &picks(), 4), Act::Close);
    }

    #[test]
    fn x_stops_the_open_item_or_else_the_selected_one() {
        let mut board = Board::default();
        let stop = Key::Text("x".to_string());
        assert_eq!(
            board.key(&stop, &picks(), 0),
            Act::Stop(Pick::Shell("job-1".to_string()))
        );
        board.open_at(1, &picks());
        board.selected = 0;
        assert_eq!(board.key(&stop, &picks(), 0), Act::Stop(Pick::Agent(1)));
        assert_eq!(Board::default().key(&stop, &[], 0), Act::Nothing);
    }

    #[test]
    fn shells_come_first_and_then_the_newest_agents() {
        let mut live = Live::default();
        live.start("one", "explore", "one", "");
        live.start("two", "explore", "two", "");
        let job = Job {
            id: "job-1".to_string(),
            command: "npm start".to_string(),
            state: "running".to_string(),
            running: true,
        };
        assert_eq!(
            items(&[job], &live),
            [
                Pick::Shell("job-1".to_string()),
                Pick::Agent(2),
                Pick::Agent(1)
            ]
        );
    }
}
