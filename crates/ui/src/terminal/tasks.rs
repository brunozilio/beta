use super::{Event, Terminal};
use crate::board::{self, Act, Background, Board, Job, Pick, View};
use crate::keys::Key;
use std::io::Write;
use std::time::{Duration, Instant};
use words::tr;

const JOBS_EVERY: Duration = Duration::from_millis(500);
const BOARD_MIN_ROWS: usize = 10;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Focus {
    #[default]
    Input,
    Pill,
    Agents,
}

#[derive(Default)]
pub(super) struct Tracker {
    pub(super) board: Option<Board>,
    pub(super) focus: Focus,
    pub(super) viewing: Option<usize>,
    pub(super) chosen: usize,
    pub(super) scroll: usize,
    pub(super) background: Option<Box<dyn Background>>,
    pub(super) jobs: Vec<Job>,
    log: String,
    polled: Option<Instant>,
}

impl Tracker {
    pub(super) fn open(&self) -> bool {
        self.board.is_some() || self.focus != Focus::Input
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
        for fed in background.fed() {
            self.live.follow(&fed);
        }
        let open = self.tracker.board.as_ref().and_then(|b| b.open.as_ref());
        self.tracker.log = open.map_or_else(String::new, |id| background.log(id));
    }

    fn picks(&self) -> Vec<Pick> {
        board::items(&self.tracker.jobs, &self.live)
    }

    pub(super) fn open_board(&mut self) {
        self.tracker.board = Some(Board::default());
        self.tracker.focus = Focus::Input;
        self.tracker.polled = None;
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
        self.act(act);
        Some(None)
    }

    fn act(&mut self, act: Act) {
        match act {
            Act::Nothing => {}
            Act::Close => self.tracker.board = None,
            Act::Stop(pick) => self.stop(&pick),
            Act::View(serial) => {
                self.tracker.board = None;
                self.view_agent(Some(serial));
            }
        }
        self.tracker.polled = None;
    }

    fn stop(&mut self, pick: &Pick) {
        let Some(background) = self.tracker.background.as_ref() else {
            return;
        };
        let said = match pick {
            Pick::Shell(id) if self.tracker.jobs.iter().any(|j| &j.id == id && j.running) => {
                background.stop_job(id).map(|()| tr!("Stopped {}", id))
            }
            Pick::Agent(serial) => match self.live.find(*serial).filter(|run| run.running()) {
                Some(run) => {
                    background.stop_agent(&run.id);
                    Ok(tr!("Stopping {}…", run.label))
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
        View {
            theme: &self.theme,
            columns: self.columns(),
            height: (rows * 2 / 3).max(BOARD_MIN_ROWS).min(rows),
            jobs: &self.tracker.jobs,
            live: &self.live,
            log: &self.tracker.log,
            notice: self.flashing(),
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
        if let Some(act) = self.tracker.board.as_mut().map(|b| b.open_at(at, &picks)) {
            self.act(act);
        }
        true
    }

    pub(super) fn pill(&self) -> Option<String> {
        let running = |agent: bool| {
            let jobs = self.tracker.jobs.iter();
            jobs.filter(|job| job.running && job.agent == agent).count()
        };
        let runs = self.live.runs().iter();
        let detached = runs.filter(|run| run.running() && run.detached).count();
        let (shells, agents) = (running(false), running(true) + detached);
        Some(match (shells, agents) {
            (0, 0) => return None,
            (1, 0) => tr!("1 shell").to_string(),
            (_, 0) => tr!("{} shells", shells),
            (0, 1) => tr!("1 background agent").to_string(),
            (0, _) => tr!("{} background agents", agents),
            _ => tr!("{} background tasks", shells + agents),
        })
    }

    pub(super) fn pill_shown(&self) -> Option<String> {
        let pill = self.pill()?;
        let focused = self.tracker.focus == Focus::Pill;
        if !focused {
            return Some(self.theme.dim(&pill));
        }
        let hint = tr!("enter to view tasks");
        Some(format!(
            "{}{}",
            self.theme.inverse(&pill),
            self.theme.dim(&format!(" · {hint}"))
        ))
    }
}
