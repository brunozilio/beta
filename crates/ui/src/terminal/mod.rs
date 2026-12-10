use std::collections::VecDeque;
use std::io::{self, BufRead, Read, Stdout, Write};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::attach::{Attachments, Image};
use super::clipboard;
use super::dialog::Dialog;
use super::editor::{History, Line, MenuEntry};
use super::keys::{Key, KeyParser};
use super::live::Live;
use super::markdown::Markdown;
use super::screen::{LEAVE, Screen};
use super::theme::{self, BULLET, POINTER, Theme, TodoLine};
use super::tty;

mod dialogs;
pub use dialogs::Watched;
mod draw;
mod input;
mod transcript;
mod turn;

const REMEMBERED_DIFFS: usize = 16;
const PASTE_ON: &str = "\x1b[?2004h";
const PASTE_OFF: &str = "\x1b[?2004l";
const ASK_BACKGROUND: &str = "\x1b]11;?\x1b\\";
const CURSOR_MARK: char = '\u{1}';
const FRAME_MS: u64 = 120;
const TICK: Duration = Duration::from_millis(60);
const FLASH: Duration = Duration::from_secs(2);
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
const FRAMES: [&str; 10] = ["·", "✢", "✳", "✶", "✻", "✽", "✻", "✶", "✳", "✢"];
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
const IDLE_FOOTER: &str = "/ for commands · @ for files · ! for shell · shift+tab for modes";
const BUSY_FOOTER: &str = "esc to interrupt";
const INPUT_HINT: &str =
    "type to queue for the next turn · ↑ edits the last queued · /btw asks on the side";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Line(String),
    CycleMode(usize),
    Rewind,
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
    diffs: VecDeque<(String, String)>,
    keys: Option<Receiver<Key>>,
    raw: Option<tty::RawMode>,
}

impl Terminal<Stdout> {
    pub fn open(menu: Vec<MenuEntry>) -> Terminal<Stdout> {
        let mut term = Terminal::new(io::stdout(), menu, tty::interactive());
        if env_text(REMOTE_CONSOLE).is_empty() {
            term.copy = clipboard::system;
            term.clipboard_image = clipboard::image;
        }
        term
    }
}

impl<W: Write> Terminal<W> {
    pub fn new(out: W, menu: Vec<MenuEntry>, interactive: bool) -> Terminal<W> {
        let (columns, rows) = if interactive {
            tty::size()
        } else {
            (FALLBACK_COLUMNS, FALLBACK_ROWS)
        };
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
        let level = theme::level(
            interactive,
            no_color,
            &env_text("TERM"),
            &env_text("COLORTERM"),
        );
        Terminal {
            out,
            screen: Screen::new(columns, rows),
            theme: Theme::new(level)
                .with_shade(theme::shade_from_colorfgbg(&env_text("COLORFGBG"))),
            interactive,
            menu,
            arguments: Vec::new(),
            files: Vec::new(),
            queued: Vec::new(),
            mode: 0,
            modes: vec![IDLE_FOOTER.to_string()],
            history: History::default(),
            line: Line::default(),
            menu_index: 0,
            menu_dismissed: false,
            hint: String::new(),
            transcript: Vec::new(),
            live: Live::default(),
            scroll: 0,
            dumped: 0,
            motion: interactive && env_text("BETA_REDUCED_MOTION").is_empty(),
            reveal: None,
            selection: None,
            flash: None,
            outbox: String::new(),
            drawn: Instant::now(),
            interrupted: None,
            quit: false,
            copy: clipboard::none,
            clipboard_image: clipboard::no_image,
            attachments: Attachments::default(),
            images: Vec::new(),
            shown: None,
            escaped: None,
            turn: None,
            tasks: Vec::new(),
            observing: None,
            folds: Vec::new(),
            calls: Vec::new(),
            stream: Stream::default(),
            dialog: None,
            diffs: VecDeque::new(),
            keys: None,
            raw: None,
        }
    }

    pub fn set_history(&mut self, history: History) {
        self.history = history;
    }

    pub fn set_arguments(&mut self, arguments: Vec<(String, Vec<MenuEntry>)>) {
        self.arguments = arguments;
    }

    pub fn set_line(&mut self, text: &str) {
        self.line = Line::of(text);
    }

    pub fn mode(&self) -> usize {
        self.mode
    }

    pub fn set_mode(&mut self, mode: usize) {
        self.mode = mode % self.modes.len().max(1);
    }

    pub fn set_modes(&mut self, footers: Vec<String>) {
        if !footers.is_empty() {
            self.modes = footers;
            self.mode = 0;
        }
    }

    pub fn set_queued(&mut self, queued: Vec<String>) -> Result<(), String> {
        self.queued = queued;
        self.refresh()
    }

    pub fn set_files(&mut self, files: Vec<String>) {
        self.files = files;
    }

    pub fn set_menu(&mut self, menu: Vec<MenuEntry>) {
        self.menu = menu;
        self.menu_index = 0;
    }

    pub fn columns(&self) -> usize {
        self.screen.columns().saturating_sub(GUTTER).max(1)
    }

    pub fn rows(&self) -> usize {
        self.screen.rows()
    }

    pub fn remember_diff(&mut self, call: String, diff: String) {
        if self.diffs.len() == REMEMBERED_DIFFS {
            self.diffs.pop_front();
        }
        self.diffs.push_back((call, diff));
    }

    pub fn take_diff(&mut self, call: &str) -> Option<String> {
        let at = self.diffs.iter().position(|(key, _)| key == call)?;
        self.diffs.remove(at).map(|(_, diff)| diff)
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }
}

impl<W: Write> Drop for Terminal<W> {
    fn drop(&mut self) {
        if self.keys.is_none() {
            return;
        }
        let tail = self.transcript[self.dumped..].join("\n");
        let _ = self.emit(&format!("{PASTE_OFF}{LEAVE}{tail}\n"));
    }
}

fn ordered((a, b): (Point, Point)) -> (Point, Point) {
    if a <= b { (a, b) } else { (b, a) }
}

fn selected_text(lines: &[String], from: Point, to: Point) -> String {
    let rows: Vec<String> = (from.0..=to.0.min(lines.len().saturating_sub(1)))
        .map(|row| {
            let start = if row == from.0 { from.1 } else { 0 };
            let end = if row == to.0 { to.1 + 1 } else { usize::MAX };
            let plain = theme::strip(&lines[row]);
            let cut: String = plain.chars().take(end).skip(start).collect();
            cut.trim_end().to_string()
        })
        .collect();
    rows.join("\n").trim_matches('\n').to_string()
}

fn overlay(frame: &mut [String], end: usize, lines: Vec<String>) {
    let end = end.min(frame.len());
    let skip = lines.len().saturating_sub(end);
    let start = end - (lines.len() - skip);
    for (slot, line) in frame[start..end]
        .iter_mut()
        .zip(lines.into_iter().skip(skip))
    {
        *slot = line;
    }
}

fn env_text(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

fn prefix(first: bool) -> String {
    if first {
        format!("{BULLET} ")
    } else {
        "  ".to_string()
    }
}

fn pick_verb() -> &'static str {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.subsec_nanos());
    VERBS[nanos as usize % VERBS.len()]
}

fn spinner_frame(elapsed: Duration) -> &'static str {
    FRAMES[(elapsed.as_millis() / u128::from(FRAME_MS)) as usize % FRAMES.len()]
}

fn echo_text(theme: &Theme, text: &str, columns: usize) -> String {
    let marker = theme.accent(&theme.bold(POINTER));
    text.split('\n')
        .flat_map(|row| theme::wrap(row, columns))
        .enumerate()
        .map(|(index, row)| match index {
            0 => format!("{marker} {row}"),
            _ => format!("  {row}"),
        })
        .map(|row| theme.band(&row, columns + 2))
        .collect::<Vec<_>>()
        .join("\n")
}

fn editor_rows(line: &Line, columns: usize) -> (Vec<String>, Option<(usize, usize)>) {
    let mut marked = String::with_capacity(line.text.len() + CURSOR_MARK.len_utf8());
    marked.push_str(&line.text[..line.cursor]);
    marked.push(CURSOR_MARK);
    marked.push_str(&line.text[line.cursor..]);
    let rows: Vec<String> = marked
        .split('\n')
        .flat_map(|row| theme::wrap(row, columns))
        .collect();
    let start = rows.len().saturating_sub(INPUT_ROWS);
    let at = rows.iter().enumerate().find_map(|(index, row)| {
        let before = &row[..row.find(CURSOR_MARK)?];
        Some((index.checked_sub(start)?, before.chars().count()))
    });
    let shown = rows
        .iter()
        .skip(start)
        .map(|row| row.replace(CURSOR_MARK, ""))
        .collect();
    (shown, at)
}

fn plain_answer<R: BufRead>(input: &mut R) -> Result<Option<String>, String> {
    loop {
        let mut line = String::new();
        let count = input
            .read_line(&mut line)
            .map_err(|e| format!("cannot read input: {e}"))?;
        if count == 0 {
            return Ok(None);
        }
        let answer = line.trim();
        if !answer.is_empty() {
            return Ok(Some(answer.to_string()));
        }
    }
}

fn spawn_reader() -> Receiver<Key> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || read_keys(io::stdin().lock(), sender));
    receiver
}

fn read_keys(mut input: impl Read, sender: Sender<Key>) {
    let mut parser = KeyParser::new();
    let mut buffer = [0u8; 1024];
    loop {
        let count = match input.read(&mut buffer) {
            Ok(0) => return,
            Ok(count) => count,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return,
        };
        for key in parser.feed(&buffer[..count]) {
            if sender.send(key).is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
