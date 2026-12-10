use super::{Event, FLASH, Terminal};
use crate::board::{self, Act, Background, Board, Job, Pick, View};
use crate::keys::Key;
use crate::theme;
use std::io::Write;
use std::time::{Duration, Instant};

const JOBS_EVERY: Duration = Duration::from_millis(500);
const BOARD_MIN_ROWS: usize = 10;
const OPEN_HINT: &str = "↓ to view";

#[derive(Default)]
pub(super) struct Tracker {
    pub(super) board: Option<Board>,
    background: Option<Box<dyn Background>>,
    jobs: Vec<Job>,
    log: String,
    polled: Option<Instant>,
}

impl Tracker {
    pub(super) fn open(&self) -> bool {
        self.board.is_some()
    }
}

impl<W: Write> Terminal<W> {
    pub fn set_background(&mut self, background: Box<dyn Background>) {
        self.tracker.background = Some(background);
        self.tracker.polled = None;
    }

    pub(super) fn poll_jobs(&mut self) {
        let Some(background) = self.tracker.background.as_ref() else {
            return;
        };
        if self
            .tracker
            .polled
            .is_some_and(|at| at.elapsed() < JOBS_EVERY)
        {
            return;
        }
        self.tracker.polled = Some(Instant::now());
        self.tracker.jobs = background.jobs();
        self.tracker.log = match self
            .tracker
            .board
            .as_ref()
            .and_then(|board| board.open.as_ref())
        {
            Some(Pick::Shell(id)) => background.log(id),
            _ => String::new(),
        };
    }

    fn picks(&self) -> Vec<Pick> {
        board::items(&self.tracker.jobs, &self.live)
    }

    pub(super) fn open_board(&mut self) -> bool {
        if self.picks().is_empty() {
            return false;
        }
        self.tracker.board = Some(Board::default());
        true
    }

    pub(super) fn board_key(&mut self, key: &Key) -> Option<Option<Event>> {
        if matches!(key, Key::Interrupt) {
            return None;
        }
        let picks = self.picks();
        let most = self
            .tracker
            .board
            .as_ref()
            .map(|board| board.most(&self.view()))?;
        let act = self.tracker.board.as_mut()?.key(key, &picks, most);
        match act {
            Act::Nothing => {}
            Act::Close => self.tracker.board = None,
            Act::Stop(pick) => self.stop(&pick),
        }
        self.tracker.polled = None;
        Some(None)
    }

    fn stop(&mut self, pick: &Pick) {
        let Some(background) = self.tracker.background.as_ref() else {
            return;
        };
        let said = match pick {
            Pick::Shell(id)
                if self
                    .tracker
                    .jobs
                    .iter()
                    .any(|job| &job.id == id && job.running) =>
            {
                background.stop_job(id).map(|()| format!("Stopped {id}"))
            }
            Pick::Agent(serial) => match self.live.find(*serial).filter(|run| run.running()) {
                Some(run) => {
                    background.stop_agent(&run.label);
                    Ok(format!("Stopping {}…", run.label))
                }
                None => return,
            },
            Pick::Shell(_) => return,
        };
        let text = said.unwrap_or_else(|problem| problem);
        self.flash = Some((text, Instant::now()));
    }

    fn view(&self) -> View<'_> {
        let rows = self.screen.rows();
        let notice = self.flash.as_ref().filter(|(_, at)| at.elapsed() < FLASH);
        View {
            theme: &self.theme,
            columns: self.columns(),
            height: (rows * 2 / 3).max(BOARD_MIN_ROWS).min(rows),
            jobs: &self.tracker.jobs,
            live: &self.live,
            log: &self.tracker.log,
            notice: notice.map(|(text, _)| text.as_str()),
        }
    }

    pub(super) fn board_rows(&self) -> Option<(Vec<String>, Vec<Option<usize>>)> {
        let board = self.tracker.board.as_ref()?;
        Some(board.lines(&self.view(), &self.picks()))
    }

    pub(super) fn board_clicked(&mut self, row: usize) -> bool {
        let Some((lines, map)) = self.board_rows() else {
            return false;
        };
        let top = self.screen.rows().saturating_sub(lines.len());
        let hit = row.checked_sub(top).and_then(|at| map.get(at).copied());
        let Some(Some(at)) = hit else {
            return false;
        };
        let picks = self.picks();
        if let Some(board) = self.tracker.board.as_mut() {
            board.open_at(at, &picks);
        }
        self.tracker.polled = None;
        true
    }

    pub(super) fn pill(&self) -> Option<String> {
        let shells = self.tracker.jobs.iter().filter(|job| job.running).count();
        let agents = self.live.running();
        let mut parts = Vec::new();
        if shells > 0 {
            parts.push(theme::plural(shells, "shell"));
        }
        if agents > 0 {
            parts.push(theme::plural(agents, "agent"));
        }
        if parts.is_empty() {
            return None;
        }
        parts.push(OPEN_HINT.to_string());
        Some(parts.join(" · "))
    }
}
