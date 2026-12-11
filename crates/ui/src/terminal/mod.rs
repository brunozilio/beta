use crate::attach::Attachments;
use crate::attach::Image;
use crate::dialog::Dialog;
use crate::editor::History;
use crate::editor::Line;
use crate::editor::MenuEntry;
use crate::keys::Key;
use crate::live::Live;
use crate::markdown::Markdown;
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
pub use crate::dialog::{Field, Filled, Step};
pub use dialogs::Watched;
mod agents;
mod closed;
mod draw;
mod editing;
mod input;
mod input_box;
pub(crate) use input_box::composer;
mod lend;
mod reader;
mod scanner;
mod selection;
mod setup;
pub use setup::Out;
mod status;
mod tasks;
use tasks::Tracker;
mod transcript;
mod turn;

const REMEMBERED_DIFFS: usize = 16;

const PASTE_ON: &str = "\x1b[?2004h";

const PASTE_OFF: &str = "\x1b[?2004l";

const ASK_BACKGROUND: &str = "\x1b]11;?\x1b\\";

const CURSOR_MARK: char = crate::dialog::CARET;

const FRAME_MS: u64 = 120;

const TICK: Duration = Duration::from_millis(60);

const FLASH: Duration = Duration::from_secs(2);

const FLASH_LONGEST: Duration = Duration::from_secs(10);

const FLASH_PER_CHAR: Duration = Duration::from_millis(60);

const QUICK: Duration = Duration::from_millis(16);

const REVEAL: Duration = Duration::from_millis(240);

const REVEAL_STEP_MS: u128 = 14;

const SHINE_STEP_MS: u128 = 60;

const SHINE_WIDTH: usize = 3;

const SHINE_REST: usize = 12;

const AGAIN: Duration = Duration::from_secs(2);

const EXIT_HINT: &str = "Press ctrl+c again to exit";

const REWIND_HINT: &str = "Press esc again to rewind";

const CLEAR_HINT: &str = "Press esc again to clear";

const NO_IMAGE: &str = "No image in the clipboard";

const REMOTE_CONSOLE: &str = "BETA_CONSOLE";

pub(crate) const FRAMES: [&str; 10] = ["·", "✢", "✳", "✶", "✻", "✽", "✻", "✶", "✳", "✢"];

const VERBS: [&str; 7] = [
    "Thinking",
    "Pondering",
    "Working",
    "Brewing",
    "Crafting",
    "Computing",
    "Musing",
];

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

const IDLE_FOOTER: &str = "/ for commands · @ for files · ! for shell · shift+tab for modes";

const BUSY_FOOTER: &str = "interrupt";

const SUGGESTION_KEY: &str = "tab to use";
const INPUT_HINT: &str =
    "type to queue for the next turn · ↑ edits the last queued · /btw asks on the side";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Line(String),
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
    at: usize,
    rows: usize,
    full: String,
}

pub type Observing = Arc<dyn Fn() -> Vec<(String, Vec<String>)> + Send + Sync>;

pub struct Terminal<W: Write> {
    out: W,
    screen: Screen,
    theme: Theme,
    interactive: bool,
    menu: Vec<MenuEntry>,
    arguments: Vec<(String, Vec<MenuEntry>)>,
    files: Vec<String>,
    queued: Vec<String>,
    mode: usize,
    modes: Vec<String>,
    history: History,
    line: Line,
    menu_index: usize,
    menu_dismissed: bool,
    hint: String,
    model: String,
    suggestion: String,
    transcript: Vec<String>,
    live: Live,
    scroll: usize,
    dumped: usize,
    motion: bool,
    reveal: Option<Instant>,
    selection: Option<(Point, Point)>,
    flash: Option<(String, Instant)>,
    outbox: String,
    drawn: Instant,
    interrupted: Option<Instant>,
    quit: bool,
    copy: fn(&str),
    clipboard_image: fn() -> Result<Option<Image>, String>,
    attachments: Attachments,
    images: Vec<Image>,
    shown: Option<(String, String)>,
    escaped: Option<Instant>,
    turn: Option<Turn>,
    tasks: Vec<TodoLine>,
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
    spoke: bool,
    farewell: String,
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
