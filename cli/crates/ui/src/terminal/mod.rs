use crate::attach::Attachments;
use crate::attach::Image;
use crate::dialog::Dialog;
use crate::editor::History;
use crate::editor::Line;
use crate::editor::MenuEntry;
use crate::keys::Key;
use crate::live::Live;
use crate::markdown::Markdown;
use crate::mention::{Known, Symbols};
use crate::screen::Screen;
use crate::theme::BULLET;
use crate::theme::Theme;
use crate::theme::TodoLine;
use crate::tty;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;
use std::time::Instant;

mod dialogs;
mod glance;
pub use crate::dialog::{Field, Filled, Step};
pub use checklist::Checked;
pub use watching::Watched;
mod reviewing;
pub use reviewing::Reviewed;
mod agents;
mod checklist;
mod closed;
mod draw;
mod editing;
mod flow;
pub use flow::Laid;
mod input;
mod input_box;
pub(crate) use input_box::composer;
mod lend;
mod reader;
mod running;
mod scanner;
mod seated;
mod selection;
mod setup;
mod shell_mode;
pub use lend::Lent;
pub use setup::Out;
mod status;
mod tasks;
mod telling;
use tasks::Tracker;
mod transcript;
mod turn;
mod turning;
mod undo;
mod vertical;
mod watching;

const REMEMBERED_DIFFS: usize = 16;

const PASTE_ON: &str = "\x1b[?2004h";

const PASTE_OFF: &str = "\x1b[?2004l";

const TITLE_SAVE: &str = "\x1b[22;0t";

const TITLE_RESTORE: &str = "\x1b[23;0t";

const ASK_BACKGROUND: &str = "\x1b]11;?\x1b\\";

const CURSOR_MARK: char = crate::dialog::CARET;

const FRAME_MS: u64 = 120;

const TICK: Duration = Duration::from_millis(120);

const FLASH: Duration = Duration::from_secs(2);

const FLASH_LONGEST: Duration = Duration::from_secs(10);

const FLASH_PER_CHAR: Duration = Duration::from_millis(60);

const QUICK: Duration = Duration::from_millis(16);

const REVEAL: Duration = Duration::from_millis(240);

const REVEAL_STEP_MS: u128 = 14;

const SHINE_STEP_MS: u128 = 120;

const SHINE_WIDTH: usize = 3;

const SHINE_REST: usize = 12;

const AGAIN: Duration = Duration::from_secs(2);

pub(crate) const FRAMES: [&str; 10] = ["·", "✢", "✳", "✶", "✻", "✽", "✻", "✶", "✳", "✢"];

const MENU_ROWS: usize = 8;

const TASK_ROWS: usize = 8;

const INPUT_ROWS: usize = 8;

const TEXT_INDENT: usize = 3;

const THOUGHT_ROWS: usize = 5;

pub const THINKING: &str = "Thinking";

const GUTTER: usize = 2;

const CLICK_SLACK: usize = 1;

pub const THOUGHT_ICON: &str = "∴";

pub const OBSERVER_ICON: &str = "◉";

pub const OBSERVER_NAME: &str = "observer";

const FALLBACK_COLUMNS: usize = 80;

const FALLBACK_ROWS: usize = 24;

const WHEEL_ROWS: usize = 3;

const BASE_ROWS: usize = 3;

pub(crate) const BOTTOM_ROWS: usize = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Line(String),
    Ask(String),
    Draft(String),
    CycleMode(usize),
    Rewind,
    Sessions,
    Unqueue,
    Interrupt,
    Eof,
    Tick,
}

enum Input {
    Key(Key),
    Idle,
    Closed,
}

struct Turn {
    started: Instant,
    label: String,
    tokens: u64,
    verb: &'static str,
}

#[derive(Default)]
struct Stream {
    partial: String,
    thinking: bool,
    open: bool,
    first: bool,
    markdown: Markdown,
    at: usize,
    since: Option<Instant>,
}

type Point = (usize, usize);

struct Fold {
    entry: usize,
    full: flow::Source,
}

pub type Observing = Arc<dyn Fn() -> Vec<(String, Vec<String>)> + Send + Sync>;

pub struct Terminal<W: Write> {
    out: W,
    screen: Screen,
    theme: Theme,
    interactive: bool,
    menu: Vec<MenuEntry>,
    arguments: Vec<(String, Vec<MenuEntry>)>,
    known: Known,
    symbols: Symbols,
    declared: std::sync::Mutex<Option<(String, Vec<String>)>>,
    queued: Vec<String>,
    mode: usize,
    modes: Vec<(String, String)>,
    history: History,
    line: Line,
    undo: undo::Undo,
    menu_index: usize,
    menu_dismissed: bool,
    hint: String,
    model: String,
    suggestion: String,
    drafts: shell_mode::Drafts,
    transcript: Vec<String>,
    flow: flow::Flow,
    live: Live,
    scroll: usize,
    motion: bool,
    reveal: Option<Instant>,
    selection: Option<(Point, Point)>,
    flash: Option<(String, Instant)>,
    outbox: String,
    drawn: Instant,
    interrupted: Option<Instant>,
    quit: bool,
    copy: fn(&str) -> bool,
    osc52: bool,
    clipboard_image: fn() -> Result<Option<Image>, String>,
    attachments: Attachments,
    images: Vec<Image>,
    shown: Option<(String, String)>,
    escaped: Option<Instant>,
    turn: Option<Turn>,
    tasks: Vec<TodoLine>,
    running: running::Running,
    observing: Option<Observing>,
    folds: Vec<Fold>,
    calls: Vec<(String, usize)>,
    stream: Stream,
    dialog: Option<Dialog>,
    kept: Option<Dialog>,
    closed: closed::Closed,
    tracker: Tracker,
    diffs: VecDeque<(String, String)>,
    keys: Option<Receiver<Key>>,
    raw: Option<tty::RawMode>,
    mirror: bool,
    held: bool,
    farewell: String,
    titled: seated::Titled,
}

fn prefix(first: bool) -> String {
    if first {
        format!("{BULLET} ")
    } else {
        "  ".to_string()
    }
}

#[cfg(test)]
mod tests;
