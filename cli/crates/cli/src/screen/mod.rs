mod acting;
mod agents;
mod asking;
mod asks;
mod background;
mod console;
mod editor;
mod events;
mod far;
mod followed;
mod forms;
mod keys;
mod lent;
mod loading;
mod mirrors;
mod ops;
mod panel;
mod phone;
mod reach;
mod replay;
mod seats;
mod signin;
mod views;
mod voiced;
pub(crate) mod zone;

pub use background::{Halted, Told, Work};
pub use console::{POLL, gauged};
pub use far::{Can, Far, Unanswered, Whose};
pub use mirrors::{Board, Outlet};
pub(crate) use ops::header;
pub use phone::PhoneOut;
pub use reach::Reach;
pub use signin::{Announced, Signing, signing};
pub use views::context;

use crate::trail::Trail;
use builtin::tools::review::{self, Verdict};
use mirrors::{Mirrors, Passing};
use ops::Op;
use remote::audit::By;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show, Task};
use signin::Offer;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use ui::terminal::Terminal;
use ui::theme::{TodoLine, TodoStatus};

const AGENT_TOOL: &str = "Agent";
const DIALOG_EDGES: usize = 5;
const DIALOG_CHROME: usize = 9;
const DIALOG_MIN_ROWS: usize = 6;
pub(crate) const GRACE: Duration = Duration::from_millis(400);

pub type Ui<W> = Arc<Mutex<Terminal<W>>>;

pub fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

type Queued = (Option<u64>, String, By);

pub struct Screen<W: Write> {
    ui: Ui<W>,
    mirrors: Arc<Mirrors<W>>,
    commanding: Arc<Mutex<Option<u64>>>,
    cancel: AtomicBool,
    moving: AtomicBool,
    signing: Mutex<Option<Option<Offer>>>,
    queue: Mutex<VecDeque<Queued>>,
    trail: OnceLock<Arc<Trail>>,
    mode: OnceLock<Arc<AtomicUsize>>,
    always: OnceLock<(builtin::modes::Always, String)>,
    pub remote: remote::Link,
    halted: Halted,
    told: Told,
    window: AtomicU64,
    pub voiced: voiced::Voiced,
}

impl<W: Write + Send + 'static> Screen<W> {
    pub fn new(ui: Ui<W>) -> Self {
        Screen {
            ui,
            mirrors: Arc::new(Mirrors::default()),
            commanding: Arc::default(),
            cancel: AtomicBool::new(false),
            moving: AtomicBool::new(false),
            signing: Mutex::new(None),
            queue: Mutex::new(VecDeque::new()),
            mode: OnceLock::new(),
            always: OnceLock::new(),
            trail: OnceLock::new(),
            remote: remote::Link::default(),
            halted: Halted::default(),
            told: Told::default(),
            window: AtomicU64::new(0),
            voiced: voiced::Voiced::default(),
        }
    }

    pub fn cancel(&self, cancelled: bool) {
        self.cancel.store(cancelled, Ordering::SeqCst);
    }

    pub fn notice(&self, text: &str) -> Result<(), String> {
        self.play(Op::Notice(text.to_string()))
    }

    pub fn brief(&self, text: &str) -> Result<(), String> {
        self.flash(text)
    }

    pub fn notice_for_now(&self, text: &str) -> Result<(), String> {
        {
            let mut stage = lock(&self.mirrors.stage);
            if stage.passing.is_none() {
                let marks = self.views().into_iter();
                let marks = marks.map(|(who, ui, _)| (who, lock(&ui).mark()));
                stage.passing = Some(Passing {
                    at: stage.ops.len(),
                    marks: marks.collect(),
                });
            }
        }
        self.notice(text)
    }

    pub fn withdraw(&self) -> Result<(), String> {
        let mut stage = lock(&self.mirrors.stage);
        let Some(passing) = stage.passing.take() else {
            return Ok(());
        };
        stage.ops.truncate(passing.at);
        let mut withdrawn = Ok(());
        for (who, at) in passing.marks {
            let retracted = lock(&self.view(who)).retract(at);
            if who.is_none() {
                withdrawn = retracted;
            }
        }
        withdrawn
    }

    fn shown(&self, event: &Show) -> Option<Op> {
        Some(match event {
            Show::Text(piece) => Op::Stream((*piece).to_string(), false),
            Show::Thinking(piece) => Op::Stream((*piece).to_string(), true),
            Show::Call { name, .. } | Show::Result { name, .. } if *name == AGENT_TOOL => {
                return None;
            }
            Show::Call {
                name,
                args,
                preview,
                ..
            } => Op::Call {
                name: (*name).to_string(),
                args: (*args).clone(),
                preview: preview.map(str::to_string),
            },
            Show::Result {
                name,
                ok,
                text,
                preview,
                ..
            } => Op::Result {
                name: (*name).to_string(),
                ok: *ok,
                text: (*text).to_string(),
                diff: preview.map(str::to_string),
            },
            Show::Usage { output, .. } => Op::Tokens(*output),
            Show::Note(_) => return None,
            Show::Tasks(tasks) => Op::Tasks(tasks.iter().map(todo).collect()),
            Show::Running(text) => Op::Running((*text).to_string()),
            agent => return self.agent(agent),
        })
    }

    fn settle<T>(&self, result: Result<T, String>, fallback: T) -> T {
        result.unwrap_or_else(|_| {
            self.cancel(true);
            fallback
        })
    }
}

fn todo((content, task): &(String, Task)) -> TodoLine {
    TodoLine {
        content: content.clone(),
        status: match task {
            Task::Pending => TodoStatus::Pending,
            Task::Running => TodoStatus::InProgress,
            Task::Finished => TodoStatus::Completed,
        },
    }
}

impl<W: Write + Send + 'static> Front for Screen<W> {
    fn show(&self, event: &Show) {
        self.voiced.show(event);
        if let Show::Note(text) = event {
            let flashed = self.brief(&words::translate(text));
            return self.settle(flashed, ());
        }
        if let Show::Usage { input, .. } = event {
            let measured = self.used(*input);
            self.settle(measured, ());
        }
        if let Some(op) = self.shown(event) {
            let shown = self.play(op);
            self.settle(shown, ());
        }
    }

    fn approve(&self, request: &Request) -> Answer {
        let answer = self.approval(request);
        let answer = self.settle(answer, Answer::No);
        if let Some(trail) = self.trail() {
            trail.approved(request, answer);
        }
        answer
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        let answer = match review::pages(questions) {
            Some(pages) => {
                let verdict = self.reviewed(&pages);
                review::answer(&self.settle(verdict, Verdict::Dismissed))
            }
            None => self.settle(self.question(questions), None),
        };
        if let Some(trail) = self.trail() {
            trail.answered(questions, answer.as_ref());
        }
        answer
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    fn attended(&self) -> bool {
        self.answerable()
    }

    fn stopped(&self, id: &str) -> bool {
        lock(&self.halted).iter().any(|each| each == id)
    }

    fn heard(&self, id: &str) -> Option<String> {
        let mut told = lock(&self.told);
        let (heard, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut *told)
            .into_iter()
            .partition(|(to, _)| to == id);
        *told = kept;
        builtin::prompts::heard(heard.into_iter().map(|(_, text)| text).collect())
    }
}
