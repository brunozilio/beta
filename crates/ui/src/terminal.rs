use std::collections::VecDeque;
use std::io::{self, BufRead, Read, Stdout, Write};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::attach::{self, Attachments, Image};
use super::clipboard;
use super::complete::{self, Completion, Kind, Sources};
use super::dialog::Dialog;
use super::editor::{History, Line, MenuEntry, edit};
use super::keys::{Key, KeyParser};
use super::live::Live;
use super::markdown::{Markdown, inline};
use super::screen::{ENTER, LEAVE, Screen};
use super::theme::{self, BULLET, POINTER, STAR, Shade, Theme, TodoLine, TodoStatus, Tone};
use super::tty;
use presence::{Answer, Asked, Presence};

const REMEMBERED_DIFFS: usize = 16;
const PASTE_ON: &str = "\x1b[?2004h";
const PASTE_OFF: &str = "\x1b[?2004l";
const FOCUS_ON: &str = "\x1b[?1004h";
const FOCUS_OFF: &str = "\x1b[?1004l";
const ASK_BACKGROUND: &str = "\x1b]11;?\x1b\\";
const BELL: &str = "\x07";
const NOTIFY_AFTER: Duration = Duration::from_secs(10);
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
const REMOTE_CONSOLE: &str = "SUPER_CONSOLE";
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
const IDLE_FOOTER: &str = "/ for commands · @ for files · shift+tab for modes";
const BUSY_FOOTER: &str = "esc to interrupt";
const INPUT_HINT: &str =
    "type to queue for the next turn · ↑ edits the last queued · /btw asks on the side";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Line(String),
    CycleMode(Mode),
    Rewind,
    Unqueue,
    Interrupt,
    Eof,
    Tick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Default,
    AcceptEdits,
    Plan,
    Bypass,
}

impl Mode {
    pub fn next(self) -> Mode {
        match self {
            Mode::Default => Mode::AcceptEdits,
            Mode::AcceptEdits => Mode::Plan,
            Mode::Plan => Mode::Bypass,
            Mode::Bypass => Mode::Default,
        }
    }

    fn footer(self) -> &'static str {
        match self {
            Mode::Default => IDLE_FOOTER,
            Mode::AcceptEdits => "⏵⏵ accept edits on",
            Mode::Plan => "⏸ plan mode on",
            Mode::Bypass => "⏵⏵ bypass permissions on",
        }
    }
}

enum Input {
    Key(Key),
    Idle,
    Closed,
}

enum Settled {
    Here(Option<usize>),
    Away(Answer),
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
    mode: Mode,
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
    focused: bool,
    notify: bool,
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
    presence: Option<Presence>,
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
            mode: Mode::Default,
            history: History::default(),
            line: Line::default(),
            menu_index: 0,
            menu_dismissed: false,
            hint: String::new(),
            transcript: Vec::new(),
            live: Live::default(),
            scroll: 0,
            dumped: 0,
            motion: interactive && env_text("SUPER_REDUCED_MOTION").is_empty(),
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
            focused: true,
            notify: interactive && env_text("SUPER_NOTIFY") != "0",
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
            presence: None,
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

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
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

    pub fn print(&mut self, text: &str) -> Result<(), String> {
        self.end_stream()?;
        self.put(&format!("\n{text}"))?;
        self.refresh()
    }

    pub fn attach(&mut self, text: &str) -> Result<(), String> {
        self.end_stream()?;
        self.put(text)?;
        self.refresh()
    }

    pub fn print_call(&mut self, name: &str, text: &str) -> Result<(), String> {
        self.print(text)?;
        if self.keys.is_some() {
            self.calls.push((name.to_string(), self.transcript.len()));
        }
        Ok(())
    }

    pub fn attach_result(&mut self, name: &str, short: &str, full: &str) -> Result<(), String> {
        self.end_stream()?;
        let Some(index) = self.calls.iter().position(|(call, _)| call == name) else {
            return self.attach_folded(short, full);
        };
        let (_, at) = self.calls.remove(index);
        if at > self.transcript.len() {
            return self.attach_folded(short, full);
        }
        let rows = self.insert_rows(at, short);
        if short != full {
            let full = full.to_string();
            self.folds.push(Fold { at, rows, full });
        }
        self.refresh()
    }

    fn insert_rows(&mut self, at: usize, text: &str) -> usize {
        let columns = self.columns();
        let rows: Vec<String> = text
            .split('\n')
            .flat_map(|row| theme::hang(row, columns))
            .collect();
        let count = rows.len();
        self.transcript.splice(at..at, rows);
        for call in self.calls.iter_mut().filter(|call| call.1 >= at) {
            call.1 += count;
        }
        for fold in self.folds.iter_mut().filter(|fold| fold.at >= at) {
            fold.at += count;
        }
        if self.scroll > 0 {
            self.scroll += count;
        }
        count
    }

    pub fn attach_folded(&mut self, short: &str, full: &str) -> Result<(), String> {
        self.end_stream()?;
        let at = self.transcript.len();
        self.put(short)?;
        if short != full {
            let rows = self.transcript.len() - at;
            let full = full.to_string();
            self.folds.push(Fold { at, rows, full });
        }
        self.refresh()
    }

    fn expand(&mut self) {
        if self.folds.is_empty() {
            self.flash = Some(("Nothing to expand".to_string(), Instant::now()));
            return;
        }
        self.expand_fold(self.folds.len() - 1);
    }

    fn expand_fold(&mut self, index: usize) {
        let fold = self.folds.remove(index);
        let end = fold.at + fold.rows;
        if end > self.transcript.len() {
            return;
        }
        let columns = self.columns();
        let rows: Vec<String> = fold
            .full
            .split('\n')
            .flat_map(|row| theme::hang(row, columns))
            .collect();
        let count = rows.len();
        self.transcript.splice(fold.at..end, rows);
        for later in self.folds.iter_mut().filter(|later| later.at >= end) {
            later.at = later.at - fold.rows + count;
        }
        if self.scroll > 0 {
            self.scroll = (self.scroll + count).saturating_sub(fold.rows);
        }
    }

    fn expand_clicked(&mut self, row: usize) -> bool {
        let room = self.room(self.input_box().len());
        let total = self.transcript.len() + usize::from(self.partial_line().is_some());
        let end = total - self.scroll.min(total.saturating_sub(room));
        let at = end.saturating_sub(room) + row;
        if row >= room || at >= end {
            return false;
        }
        let hit = self
            .folds
            .iter()
            .position(|fold| (fold.at..fold.at + fold.rows).contains(&at));
        if let Some(index) = hit {
            self.expand_fold(index);
        }
        hit.is_some()
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.end_stream()?;
        self.transcript.clear();
        self.folds.clear();
        self.calls.clear();
        self.scroll = 0;
        self.dumped = 0;
        self.refresh()
    }

    pub fn stream(&mut self, delta: &str, thinking: bool) -> Result<(), String> {
        let text = if self.stream.open && self.stream.thinking == thinking {
            delta
        } else {
            if delta.trim().is_empty() {
                return Ok(());
            }
            self.open_stream(thinking)?;
            delta.trim_start()
        };
        let joined = format!("{}{text}", self.stream.partial);
        let columns = self.columns().saturating_sub(TEXT_INDENT).max(1);
        let mut rows: Vec<String> = joined
            .split('\n')
            .flat_map(|row| theme::wrap(row, columns))
            .collect();
        self.stream.partial = rows.pop().unwrap_or_default();
        for row in &rows {
            self.commit(row)?;
        }
        self.refresh()
    }

    pub fn end_stream(&mut self) -> Result<(), String> {
        if !self.stream.open {
            return Ok(());
        }
        self.stream.open = false;
        let partial = std::mem::take(&mut self.stream.partial);
        if !partial.is_empty() {
            self.commit(&partial)?;
        }
        if self.stream.thinking {
            self.collapse_thought();
        }
        self.refresh()
    }

    fn collapse_thought(&mut self) {
        let head = self.stream.at + 1;
        if self.keys.is_none() || head >= self.transcript.len() {
            return;
        }
        let seconds = self
            .stream
            .since
            .map_or(0, |since| since.elapsed().as_secs());
        let title = format!("{THOUGHT_ICON} Thought for {seconds}s");
        let mut full = vec![self.theme.thought(&title)];
        full.extend(self.transcript.drain(head..).skip(1));
        let short = format!(
            "{} {}",
            self.theme.thought(&title),
            self.theme.dim(theme::EXPAND_HINT)
        );
        if self.scroll > 0 {
            self.scroll = (self.scroll + 1).saturating_sub(full.len());
        }
        self.transcript.push(short);
        self.folds.push(Fold {
            at: head,
            rows: 1,
            full: full.join("\n"),
        });
    }

    pub fn begin_turn(&mut self) -> Result<(), String> {
        self.start()?;
        self.calls.clear();
        if self
            .tasks
            .iter()
            .all(|task| task.status == TodoStatus::Completed)
        {
            self.tasks.clear();
        }
        self.turn = Some(Turn {
            started: Instant::now(),
            label: THINKING.to_string(),
            tokens: 0,
            verb: pick_verb(),
        });
        self.refresh()
    }

    pub fn end_turn(&mut self) -> Result<(), String> {
        self.end_stream()?;
        self.live.clear();
        if let Some(turn) = self.turn.take()
            && turn.started.elapsed() >= NOTIFY_AFTER
        {
            self.notify(&format!("{} finished", ::sys::brand::shown_title()));
        }
        self.refresh()
    }

    pub fn set_label(&mut self, label: &str) -> Result<(), String> {
        self.end_stream()?;
        if let Some(turn) = self.turn.as_mut() {
            turn.label = label.to_string();
        }
        self.refresh()
    }

    pub fn agent_start(&mut self, label: &str) -> Result<(), String> {
        self.live.start(label);
        self.refresh()
    }

    pub fn agent_step(&mut self, label: &str, step: &str) -> Result<(), String> {
        self.live.step(label, step);
        self.refresh()
    }

    pub fn agent_tokens(&mut self, label: &str, count: u64) {
        self.live.tokens(label, count);
        self.add_tokens(count);
    }

    pub fn agent_done(&mut self) -> Option<String> {
        self.live.finish()
    }

    pub fn add_tokens(&mut self, count: u64) {
        if let Some(turn) = self.turn.as_mut() {
            turn.tokens = turn.tokens.saturating_add(count);
        }
    }

    pub fn set_observing(&mut self, observing: Observing) {
        self.observing = Some(observing);
    }

    pub fn set_tasks(&mut self, tasks: Vec<TodoLine>) {
        self.tasks = tasks;
    }

    pub fn read_line(&mut self) -> Result<Option<String>, String> {
        self.emit("> ")?;
        let stdin = io::stdin();
        let mut input = stdin.lock();
        plain_answer(&mut input)
    }

    pub fn prompt(&mut self, hint: &str) -> Result<(), String> {
        self.end_stream()?;
        self.hint = hint.to_string();
        self.start()?;
        self.refresh()
    }

    pub fn take_images(&mut self) -> Vec<Image> {
        std::mem::take(&mut self.images)
    }

    pub fn echo(&mut self, text: &str) -> Result<(), String> {
        let shown = match self.shown.take() {
            Some((sent, shown)) if sent == text => shown,
            _ => text.to_string(),
        };
        let echo = echo_text(
            &self.theme,
            &shown,
            self.columns().saturating_sub(TEXT_INDENT),
        );
        self.print(&echo)
    }

    pub fn poll_event(&mut self) -> Result<Event, String> {
        self.start()?;
        if self.quit && self.turn.is_none() {
            return Ok(Event::Eof);
        }
        loop {
            match self.keys.as_ref().map(Receiver::try_recv) {
                Some(Ok(key)) => {
                    let event = self.on_key(key);
                    self.refresh()?;
                    if let Some(event) = event {
                        return Ok(event);
                    }
                }
                Some(Err(TryRecvError::Empty)) => {
                    if self.drawn.elapsed() >= self.pace() {
                        self.refresh()?;
                    }
                    return Ok(Event::Tick);
                }
                _ => return Ok(Event::Eof),
            }
        }
    }

    pub fn choose(
        &mut self,
        title: &str,
        body: &[&str],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        if !self.interactive || choices.is_empty() {
            return Ok(None);
        }
        self.start()?;
        self.end_stream()?;
        self.notify(&format!("{} needs your input", ::sys::brand::shown_title()));
        self.publish(Asked {
            title: ::sys::ansi::strip(title),
            body: body.iter().map(|line| ::sys::ansi::strip(line)).collect(),
            choices: choices.iter().map(|c| ::sys::ansi::strip(c)).collect(),
            ..Asked::default()
        });
        self.show_dialog(Dialog::new(title, body, choices))
    }

    pub fn ask(
        &mut self,
        title: &str,
        choices: &[&str],
        hints: &[&str],
        multi: bool,
    ) -> Result<Option<Vec<String>>, String> {
        if !self.interactive || choices.is_empty() {
            return Ok(None);
        }
        self.start()?;
        self.end_stream()?;
        self.notify(&format!("{} needs your input", ::sys::brand::shown_title()));
        self.publish(Asked {
            title: ::sys::ansi::strip(title),
            choices: choices.iter().map(|c| ::sys::ansi::strip(c)).collect(),
            hints: hints.iter().map(|h| ::sys::ansi::strip(h)).collect(),
            free: true,
            multi,
            ..Asked::default()
        });
        self.dialog = Some(Dialog::new(title, &[], choices).open_ended(hints, multi));
        self.refresh()?;
        let answer = self.dialog_answer();
        let picked = self.dialog.take().map(|dialog| dialog.picked());
        self.settle();
        self.refresh()?;
        Ok(match answer? {
            Settled::Here(answer) => answer.and(picked),
            Settled::Away(Answer::Text(text)) => Some(vec![text]),
            Settled::Away(Answer::Picks(picks)) => Some(
                picks
                    .iter()
                    .filter_map(|at| choices.get(*at).map(|c| c.to_string()))
                    .collect(),
            ),
        })
    }

    pub fn set_presence(&mut self, presence: Presence) {
        self.presence = Some(presence);
    }

    pub fn presence(&mut self) -> Option<&mut Presence> {
        self.presence.as_mut()
    }

    fn publish(&mut self, asked: Asked) {
        if let Some(presence) = self.presence.as_mut() {
            presence.ask(asked);
        }
    }

    fn settle(&mut self) {
        if let Some(presence) = self.presence.as_mut() {
            presence.settle();
        }
    }

    pub fn pick(
        &mut self,
        title: &str,
        choices: &[&str],
        previews: Vec<Vec<String>>,
    ) -> Result<Option<usize>, String> {
        if !self.interactive || choices.is_empty() {
            return Ok(None);
        }
        self.start()?;
        self.end_stream()?;
        self.show_dialog(Dialog::new(title, &[], choices).searchable(previews))
    }

    pub fn panel(&mut self, title: &str, body: &[String]) -> Result<bool, String> {
        if !self.interactive {
            return Ok(false);
        }
        self.start()?;
        self.end_stream()?;
        self.show_dialog(Dialog::panel(title, body))?;
        Ok(true)
    }

    fn show_dialog(&mut self, dialog: Dialog) -> Result<Option<usize>, String> {
        self.dialog = Some(dialog);
        self.refresh()?;
        let answer = self.dialog_answer();
        self.dialog = None;
        self.settle();
        self.refresh()?;
        Ok(match answer? {
            Settled::Here(answer) => answer,
            Settled::Away(Answer::Picks(picks)) => picks.first().copied(),
            Settled::Away(Answer::Text(_)) => None,
        })
    }

    pub fn confirm(&mut self, title: &str, body: &[&str]) -> Result<bool, String> {
        Ok(self.choose(title, body, &["Yes", "No"])? == Some(0))
    }

    fn emit(&mut self, codes: &str) -> Result<(), String> {
        self.out
            .write_all(codes.as_bytes())
            .and_then(|()| self.out.flush())
            .map_err(|e| format!("cannot write to the terminal: {e}"))
    }

    fn put(&mut self, text: &str) -> Result<(), String> {
        if !self.interactive {
            return self.emit(&format!("{text}\n"));
        }
        let columns = self.columns();
        let before = self.transcript.len();
        self.transcript
            .extend(text.split('\n').flat_map(|row| theme::hang(row, columns)));
        if self.scroll > 0 {
            self.scroll += self.transcript.len() - before;
        }
        if self.keys.is_some() {
            return Ok(());
        }
        self.dumped = self.transcript.len();
        self.emit(&format!("{text}\n"))
    }

    fn refresh(&mut self) -> Result<(), String> {
        if self.keys.is_none() {
            return Ok(());
        }
        self.drawn = Instant::now();
        if let Some(presence) = self.presence.as_mut() {
            presence.beat();
        }
        let (columns, rows) = tty::size();
        self.screen.resize(columns, rows);
        let open = self.dialog.is_some() || self.completion().is_some();
        self.reveal = match (open, self.reveal) {
            (true, None) if self.motion => Some(Instant::now()),
            (true, since) => since,
            (false, _) => None,
        };
        let pad = " ".repeat(GUTTER);
        let frame: Vec<String> = self
            .frame()
            .into_iter()
            .map(|row| format!("{pad}{row}"))
            .collect();
        let cursor = self.cursor().map(|(row, column)| (row, column + GUTTER));
        let mut codes = std::mem::take(&mut self.outbox);
        codes.push_str(&self.screen.render(&frame, cursor));
        if codes.is_empty() {
            return Ok(());
        }
        self.emit(&codes)
    }

    fn start(&mut self) -> Result<(), String> {
        if !self.interactive || self.keys.is_some() {
            return Ok(());
        }
        self.raw = Some(tty::enter_raw()?);
        self.keys = Some(spawn_reader());
        self.emit(&format!("{ENTER}{PASTE_ON}{FOCUS_ON}{ASK_BACKGROUND}"))
    }

    fn pace(&self) -> Duration {
        match self.reveal {
            Some(since) if since.elapsed() < REVEAL => QUICK,
            _ => TICK,
        }
    }

    fn revealed(&self, mut lines: Vec<String>) -> Vec<String> {
        if let Some(since) = self.reveal {
            let steps = since.elapsed().as_millis() / REVEAL_STEP_MS;
            lines.truncate(1 + steps as usize);
        }
        lines
    }

    fn cursor(&self) -> Option<(usize, usize)> {
        if self.dialog.is_some() {
            return None;
        }
        let (lines, at) = self.input();
        let top = self.screen.rows().checked_sub(lines.len() + 1)?;
        at.map(|(row, column)| (top + row, column))
    }

    fn receive(&self, wait: Duration) -> Input {
        match self.keys.as_ref().map(|keys| keys.recv_timeout(wait)) {
            Some(Ok(key)) => Input::Key(key),
            Some(Err(RecvTimeoutError::Timeout)) => Input::Idle,
            _ => Input::Closed,
        }
    }

    fn dialog_key(&mut self) -> Result<Result<Key, Answer>, String> {
        loop {
            match self.receive(self.pace()) {
                Input::Key(key) => return Ok(Ok(key)),
                Input::Closed => return Ok(Ok(Key::Eof)),
                Input::Idle => {}
            }
            if let Some(answer) = self.presence.as_mut().and_then(Presence::answer) {
                return Ok(Err(answer));
            }
            self.refresh()?;
        }
    }

    fn dialog_answer(&mut self) -> Result<Settled, String> {
        loop {
            let key = match self.dialog_key()? {
                Ok(key) => key,
                Err(answer) => return Ok(Settled::Away(answer)),
            };
            if let Key::FocusIn | Key::FocusOut | Key::Background { .. } = key {
                self.special_key(&key);
                self.refresh()?;
                continue;
            }
            if let Key::Press(..) | Key::Drag(..) | Key::Release(..) = key {
                self.selected(&key);
                self.refresh()?;
                continue;
            }
            let Some(dialog) = self.dialog.as_mut() else {
                return Ok(Settled::Here(None));
            };
            if let Some(answer) = dialog.answer(&key) {
                return Ok(Settled::Here(answer));
            }
            self.refresh()?;
        }
    }

    fn open_stream(&mut self, thinking: bool) -> Result<(), String> {
        self.end_stream()?;
        let head = if thinking {
            format!("\n{}", self.theme.thought(&format!("{STAR} Thinking…")))
        } else {
            String::new()
        };
        let at = self.transcript.len();
        self.put(&head)?;
        self.stream = Stream {
            partial: String::new(),
            thinking,
            open: true,
            first: !thinking,
            markdown: Markdown::new(),
            at,
            since: Some(Instant::now()),
        };
        Ok(())
    }

    fn commit(&mut self, row: &str) -> Result<(), String> {
        let rendered = if self.stream.thinking {
            Some(self.theme.thought(row))
        } else {
            self.stream.markdown.line(&self.theme, row)
        };
        let Some(text) = rendered else {
            return Ok(());
        };
        let line = format!("{}{text}", prefix(self.stream.first));
        self.put(&line)?;
        self.stream.first = false;
        Ok(())
    }

    fn scrolled(&mut self, key: &Key) -> bool {
        let room = self.room(self.input_box().len());
        let page = room.saturating_sub(1).max(1);
        let most = self.transcript.len().saturating_sub(room);
        self.scroll = match key {
            Key::PageUp => (self.scroll + page).min(most),
            Key::WheelUp => (self.scroll + WHEEL_ROWS).min(most),
            Key::PageDown => self.scroll.saturating_sub(page),
            Key::WheelDown => self.scroll.saturating_sub(WHEEL_ROWS),
            _ => return false,
        };
        true
    }

    fn selected(&mut self, key: &Key) -> bool {
        let inside = |column: &usize| column.saturating_sub(GUTTER);
        match (key, self.selection) {
            (Key::Press(row, column), _) => {
                let at = (*row, inside(column));
                self.selection = Some((at, at));
            }
            (Key::Drag(row, column), Some((anchor, _))) => {
                self.selection = Some((anchor, (*row, inside(column))));
            }
            (Key::Release(row, column), Some((anchor, _))) => {
                let at = (*row, inside(column));
                self.selection = Some((anchor, at));
                let click = anchor.0 == at.0 && anchor.1.abs_diff(at.1) <= CLICK_SLACK;
                if click && self.dialog.is_none() && self.expand_clicked(*row) {
                    self.selection = None;
                    return true;
                }
                self.copy_selection();
            }
            (Key::Drag(..) | Key::Release(..), None) | (Key::Unknown, _) => {}
            _ => return false,
        }
        true
    }

    fn copy_selection(&mut self) {
        let Some((from, to)) = self.selection.map(ordered) else {
            return;
        };
        let text = selected_text(&self.layout(), from, to);
        if from == to || text.is_empty() {
            self.selection = None;
            return;
        }
        (self.copy)(&text);
        self.outbox.push_str(&clipboard::osc52(&text));
        let count = theme::plural(text.chars().count(), "character");
        self.flash = Some((format!("Copied {count}"), Instant::now()));
    }

    fn notify(&mut self, message: &str) {
        if self.notify && !self.focused {
            self.outbox
                .push_str(&format!("\x1b]9;{message}{BELL}{BELL}"));
        }
    }

    fn paste(&mut self, text: &str) {
        let inserted = match attach::image_path(text) {
            Some(path) => match attach::read_image(&path) {
                Ok(image) => self.attachments.image(image),
                Err(e) => {
                    self.flash = Some((e, Instant::now()));
                    return;
                }
            },
            None => self.attachments.paste(text),
        };
        edit(&mut self.line, &Key::Text(inserted));
    }

    fn paste_clipboard_image(&mut self) {
        match (self.clipboard_image)() {
            Ok(Some(image)) => {
                let tag = self.attachments.image(image);
                edit(&mut self.line, &Key::Text(tag));
            }
            Ok(None) => self.flash = Some((NO_IMAGE.to_string(), Instant::now())),
            Err(e) => self.flash = Some((e, Instant::now())),
        }
    }

    fn special_key(&mut self, key: &Key) -> Option<Option<Event>> {
        match key {
            Key::FocusIn => self.focused = true,
            Key::FocusOut => self.focused = false,
            Key::Background { light } => self.shade(*light),
            Key::BackTab => {
                self.mode = self.mode.next();
                return Some(Some(Event::CycleMode(self.mode)));
            }
            Key::Paste(text) => self.paste(text),
            Key::PasteImage => self.paste_clipboard_image(),
            Key::Expand => self.expand(),
            _ => return None,
        }
        Some(None)
    }

    fn shade(&mut self, light: bool) {
        let shade = if light { Shade::Light } else { Shade::Dark };
        self.theme = self.theme.with_shade(shade);
    }

    fn on_key(&mut self, key: Key) -> Option<Event> {
        if let Some(event) = self.special_key(&key) {
            return event;
        }
        if self.scrolled(&key) || self.selected(&key) {
            return None;
        }
        self.selection = None;
        match self.completion() {
            Some(found) if matches!(key, Key::Tab | Key::Enter | Key::Up | Key::Down) => {
                self.menu_key(&found, &key)
            }
            _ => self.prompt_key(key),
        }
    }

    fn menu_key(&mut self, found: &Completion, key: &Key) -> Option<Event> {
        let count = found.entries.len();
        let entry = &found.entries[self.menu_index.min(count - 1)];
        match (key, found.kind) {
            (Key::Up, _) => self.menu_index = (self.menu_index + count - 1) % count,
            (Key::Down, _) => self.menu_index = (self.menu_index + 1) % count,
            (Key::Enter, Kind::Command) => return self.submit(&entry.name.clone()),
            (Key::Enter, Kind::Argument) => {
                let line = complete::apply(&self.line, found, entry);
                return self.submit(&line.text);
            }
            _ => {
                self.line = complete::apply(&self.line, found, entry);
                self.menu_index = 0;
            }
        }
        None
    }

    fn completion(&self) -> Option<Completion> {
        if self.menu_dismissed {
            return None;
        }
        let sources = Sources {
            commands: &self.menu,
            arguments: &self.arguments,
            files: &self.files,
        };
        complete::complete(&self.line, &sources)
    }

    fn prompt_key(&mut self, key: Key) -> Option<Event> {
        match key {
            Key::Interrupt => self.interrupt(),
            Key::Escape => self.escape(),
            Key::Eof => (self.turn.is_none() && self.line.text.is_empty()).then_some(Event::Eof),
            Key::Enter => {
                let text = self.line.text.clone();
                self.submit(&text)
            }
            Key::Up
                if self.turn.is_some() && self.line.text.is_empty() && !self.queued.is_empty() =>
            {
                let last = self.queued.pop().unwrap_or_default();
                self.line = Line::of(&last);
                Some(Event::Unqueue)
            }
            Key::Up => {
                let found = self.history.older(&self.line.text);
                self.recall(found)
            }
            Key::Down => {
                let found = self.history.newer();
                self.recall(found)
            }
            Key::Tab => None,
            other => {
                edit(&mut self.line, &other);
                self.menu_index = 0;
                self.menu_dismissed = false;
                None
            }
        }
    }

    fn recall(&mut self, found: Option<String>) -> Option<Event> {
        if let Some(text) = found {
            self.line = Line::of(&text);
            self.menu_dismissed = true;
        }
        None
    }

    fn interrupt(&mut self) -> Option<Event> {
        if self.turn.is_some() {
            let again = self.interrupted.is_some_and(|at| at.elapsed() < AGAIN);
            self.quit = again;
            self.interrupted = Some(Instant::now());
            self.flash = Some((EXIT_HINT.to_string(), Instant::now()));
            Some(Event::Interrupt)
        } else if !self.line.text.is_empty() {
            self.line = Line::default();
            None
        } else {
            Some(Event::Eof)
        }
    }

    fn escape(&mut self) -> Option<Event> {
        if self.completion().is_some() {
            self.menu_dismissed = true;
            return None;
        }
        if self.turn.is_some() {
            return Some(Event::Interrupt);
        }
        let again = self.escaped.take().is_some_and(|at| at.elapsed() < AGAIN);
        let empty = self.line.text.is_empty();
        match (again, empty) {
            (true, true) => Some(Event::Rewind),
            (true, false) => {
                self.line = Line::default();
                None
            }
            (false, _) => {
                self.escaped = Some(Instant::now());
                let hint = if empty { REWIND_HINT } else { CLEAR_HINT };
                self.flash = Some((hint.to_string(), Instant::now()));
                None
            }
        }
    }

    fn submit(&mut self, text: &str) -> Option<Event> {
        let value = text.trim().to_string();
        self.line = Line::default();
        self.menu_index = 0;
        self.menu_dismissed = false;
        if value.is_empty() {
            return None;
        }
        self.scroll = 0;
        let sent = self.attachments.expand(&value);
        self.images.extend(self.attachments.take_images(&value));
        if let Err(e) = self.history.add(&sent) {
            self.flash = Some((e, Instant::now()));
        }
        self.shown = Some((sent.clone(), value));
        Some(Event::Line(sent))
    }

    fn room(&self, input_rows: usize) -> usize {
        self.screen.rows().saturating_sub(
            input_rows
                + BASE_ROWS
                + self.queued.len()
                + self.live.height(self.columns().saturating_sub(1))
                + self.observer_rows().len()
                + self.task_rows().len(),
        )
    }

    fn frame(&self) -> Vec<String> {
        let mut frame = self.layout();
        let Some((from, to)) = self.selection.map(ordered) else {
            return frame;
        };
        for (row, line) in frame.iter_mut().enumerate().take(to.0 + 1).skip(from.0) {
            let start = if row == from.0 { from.1 } else { 0 };
            let end = if row == to.0 { to.1 + 1 } else { usize::MAX };
            *line = theme::highlight(line, start, end);
        }
        frame
    }

    fn layout(&self) -> Vec<String> {
        let rows = self.screen.rows();
        let input = self.input_box();
        let menu_end = rows.saturating_sub(input.len() + 1);
        let mut frame = self.history_rows(self.room(input.len()));
        let filled = frame.len();
        frame.resize(rows, String::new());
        if let Some(dialog) = &self.dialog {
            let lines = if dialog.panel {
                dialog.panel_lines(&self.theme, self.columns(), rows)
            } else {
                dialog.lines(&self.theme, self.columns())
            };
            overlay(&mut frame, rows, self.revealed(lines));
            return frame;
        }
        let mut base = vec![self.scroll_hint()];
        base.extend(
            self.live
                .lines(&self.theme, self.columns().saturating_sub(1)),
        );
        base.extend(self.observer_rows());
        base.push(self.status_row());
        base.extend(self.task_rows());
        base.extend(self.queued_rows());
        let mut bottom = input;
        bottom.push(self.footer());
        let live_end = (filled + base.len()).min(rows.saturating_sub(bottom.len()));
        overlay(&mut frame, live_end, base);
        overlay(&mut frame, rows, bottom);
        overlay(&mut frame, menu_end, self.revealed(self.menu_block()));
        frame
    }

    fn history_rows(&self, room: usize) -> Vec<String> {
        let partial = self.partial_line();
        let hidden = self.hidden_thought(partial.is_some());
        let shown: Vec<&String> = self.transcript[..hidden.start]
            .iter()
            .chain(&self.transcript[hidden.end..])
            .chain(partial.as_ref())
            .collect();
        let total = shown.len();
        let end = total - self.scroll.min(total.saturating_sub(room));
        shown[end.saturating_sub(room)..end]
            .iter()
            .map(|row| (*row).clone())
            .collect()
    }

    fn hidden_thought(&self, partial: bool) -> std::ops::Range<usize> {
        let stream = &self.stream;
        if !stream.open || !stream.thinking || self.keys.is_none() {
            return 0..0;
        }
        let first = (stream.at + 2).min(self.transcript.len());
        let keep = THOUGHT_ROWS.saturating_sub(usize::from(partial));
        let end = self.transcript.len().saturating_sub(keep).max(first);
        first..end
    }

    fn scroll_hint(&self) -> String {
        if let Some((text, _)) = self.flash.as_ref().filter(|(_, at)| at.elapsed() < FLASH) {
            return self.theme.dim(&format!("  {text}"));
        }
        if self.scroll == 0 {
            return String::new();
        }
        let below = theme::plural(self.scroll, "row");
        self.theme
            .dim(&format!("  ↓ {below} below · page down to follow"))
    }

    fn queued_rows(&self) -> Vec<String> {
        let room = self.columns().saturating_sub(16);
        self.queued
            .iter()
            .map(|text| {
                let first = text.lines().next().unwrap_or("");
                self.theme
                    .dim(&format!("  ⏵ queued · {}", theme::clip(first, room)))
            })
            .collect()
    }

    fn observer_rows(&self) -> Vec<String> {
        let names = self
            .observing
            .as_ref()
            .map_or_else(Vec::new, |probe| probe());
        let room = self.columns().saturating_sub(theme::BRANCH_INDENT);
        let mut rows = Vec::new();
        for (name, thought) in &names {
            let label = match name.as_str() {
                OBSERVER_NAME => format!("{OBSERVER_ICON} Observer reviewing…"),
                _ => format!("{OBSERVER_ICON} Observer · {name} reviewing…"),
            };
            rows.push(self.theme.cyan(&label));
            let wrapped: Vec<String> = thought
                .iter()
                .flat_map(|line| theme::wrap(line, room))
                .collect();
            let tail = &wrapped[wrapped.len().saturating_sub(THOUGHT_ROWS)..];
            let lines: Vec<String> = tail.iter().map(|line| self.theme.thought(line)).collect();
            if !lines.is_empty() {
                rows.extend(
                    theme::branch(&self.theme, &lines)
                        .split('\n')
                        .map(str::to_string),
                );
            }
        }
        rows
    }

    fn status_row(&self) -> String {
        self.turn
            .as_ref()
            .map_or(String::new(), |turn| self.status_line(turn))
    }

    fn partial_line(&self) -> Option<String> {
        let stream = &self.stream;
        if !stream.open || stream.partial.is_empty() {
            return None;
        }
        let shown = if stream.thinking {
            self.theme.thought(&stream.partial)
        } else {
            inline(&self.theme, &stream.partial)
        };
        Some(format!("{}{shown}", prefix(stream.first)))
    }

    fn task_rows(&self) -> Vec<String> {
        if self.turn.is_none() || self.tasks.is_empty() {
            return Vec::new();
        }
        let mut lines = theme::todo_lines(&self.theme, &self.tasks);
        let hidden = lines.len().saturating_sub(TASK_ROWS);
        lines.truncate(TASK_ROWS);
        if hidden > 0 {
            lines.push(self.theme.dim(&format!("… +{hidden} more")));
        }
        theme::branch(&self.theme, &lines)
            .split('\n')
            .map(str::to_string)
            .collect()
    }

    fn status_line(&self, turn: &Turn) -> String {
        let elapsed = turn.started.elapsed();
        let tokens = if turn.tokens > 0 {
            format!(" · ↓ {} tokens", theme::format_tokens(turn.tokens))
        } else {
            String::new()
        };
        let current = self
            .tasks
            .iter()
            .find(|task| task.status == TodoStatus::InProgress)
            .map(|task| task.content.as_str());
        let shown = if turn.label == THINKING {
            current.unwrap_or(turn.verb)
        } else {
            turn.label.as_str()
        };
        let spinner = if self.motion {
            spinner_frame(elapsed)
        } else {
            STAR
        };
        let status = format!("{spinner} {shown}…");
        let counter = format!("({}s{tokens} · {BUSY_FOOTER})", elapsed.as_secs());
        format!(
            "{} {}",
            self.shine(&status, elapsed),
            self.theme.dim(&counter)
        )
    }

    fn shine(&self, text: &str, elapsed: Duration) -> String {
        if !self.motion {
            return self.theme.accent(text);
        }
        let chars: Vec<char> = text.chars().collect();
        let step = (elapsed.as_millis() / SHINE_STEP_MS) as usize;
        let from = (step % (chars.len() + SHINE_REST)).min(chars.len());
        let to = (from + SHINE_WIDTH).min(chars.len());
        let part = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
        format!(
            "{}{}{}",
            self.theme.accent(&part(0, from)),
            self.theme.bold(&self.theme.accent(&part(from, to))),
            self.theme.accent(&part(to, chars.len()))
        )
    }

    fn input_box(&self) -> Vec<String> {
        self.input().0
    }

    fn input(&self) -> (Vec<String>, Option<(usize, usize)>) {
        let columns = self.columns().saturating_sub(1);
        let (rows, at) = editor_rows(&self.line, columns.saturating_sub(6));
        let placeholder = if self.line.text.is_empty() && self.turn.is_some() {
            let hint = theme::clip(INPUT_HINT, columns.saturating_sub(9));
            self.theme.dim(&format!(" {hint}"))
        } else {
            String::new()
        };
        let lines: Vec<String> = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let marker = if index == 0 {
                    self.theme.accent(&self.theme.bold(POINTER))
                } else {
                    " ".to_string()
                };
                format!("{marker} {row}{placeholder}")
            })
            .collect();
        let framed = theme::frame(&self.theme, &lines, columns, Tone::Dim);
        (framed, at.map(|(row, column)| (row + 1, column + 4)))
    }

    fn footer(&self) -> String {
        let left = match (self.mode, self.turn.is_some()) {
            (Mode::Default, true) => BUSY_FOOTER,
            (mode, _) => mode.footer(),
        };
        let left = match self.mode {
            Mode::Default => self.theme.dim(&format!("  {left}")),
            Mode::Bypass => format!("  {}", self.theme.red(left)),
            _ => format!("  {}", self.theme.accent(left)),
        };
        let right = self.theme.dim(&format!("{}  ", self.hint));
        theme::spread(&left, &right, self.columns().saturating_sub(1))
    }

    fn menu_block(&self) -> Vec<String> {
        let Some(found) = self.completion() else {
            return Vec::new();
        };
        let rule = "─".repeat(self.columns().saturating_sub(1));
        let mut lines = vec![self.theme.dim(&rule)];
        lines.extend(self.menu_lines(&found.entries));
        lines
    }

    fn menu_lines(&self, entries: &[MenuEntry]) -> Vec<String> {
        let room = self.columns().saturating_sub(30).max(10);
        theme::window_around(entries.len(), self.menu_index, MENU_ROWS)
            .map(|row| {
                let entry = &entries[row];
                let name = format!("{:<23}", entry.name);
                let about = theme::clip(&entry.description, room);
                if row == self.menu_index {
                    let text = format!("{POINTER} {name} {about}");
                    self.theme.accent(&self.theme.bold(&text))
                } else {
                    format!("  {name} {}", self.theme.dim(&about))
                }
            })
            .collect()
    }
}

impl<W: Write> Drop for Terminal<W> {
    fn drop(&mut self) {
        if self.keys.is_none() {
            return;
        }
        let tail = self.transcript[self.dumped..].join("\n");
        let _ = self.emit(&format!("{FOCUS_OFF}{PASTE_OFF}{LEAVE}{tail}\n"));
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
mod tests {
    use super::*;
    use crate::theme::Level;

    fn menu() -> Vec<MenuEntry> {
        ["help", "hello", "exit"]
            .iter()
            .map(|name| MenuEntry {
                name: name.to_string(),
                description: format!("{name} desc"),
            })
            .collect()
    }

    fn quiet() -> Terminal<Vec<u8>> {
        Terminal::new(Vec::new(), menu(), false)
    }

    fn type_text(term: &mut Terminal<Vec<u8>>, text: &str) {
        for c in text.chars() {
            term.on_key(Key::Text(c.to_string()));
        }
    }

    fn output(term: &Terminal<Vec<u8>>) -> String {
        String::from_utf8_lossy(&term.out).into_owned()
    }

    fn busy(term: &mut Terminal<Vec<u8>>, label: &str) {
        term.turn = Some(Turn {
            started: Instant::now(),
            label: label.to_string(),
            tokens: 0,
            verb: "Working",
        });
    }

    #[test]
    fn typed_text_is_submitted_on_enter_and_cleared() {
        let mut term = quiet();
        type_text(&mut term, "hi");
        assert_eq!(term.on_key(Key::Enter), Some(Event::Line("hi".to_string())));
        assert_eq!(term.line, Line::default());
    }

    #[test]
    fn enter_on_empty_or_blank_text_keeps_waiting() {
        let mut term = quiet();
        assert_eq!(term.on_key(Key::Enter), None);
        type_text(&mut term, "   ");
        assert_eq!(term.on_key(Key::Enter), None);
    }

    #[test]
    fn typing_a_slash_shows_the_matching_commands() {
        let mut term = quiet();
        type_text(&mut term, "/he");
        let lines = term.frame();
        assert!(lines.iter().any(|line| line.contains("/help")));
        assert!(lines.iter().any(|line| line.contains("/hello")));
        assert!(!lines.iter().any(|line| line.contains("/exit")));
    }

    #[test]
    fn tab_completes_the_selected_command() {
        let mut term = quiet();
        type_text(&mut term, "/he");
        assert_eq!(term.on_key(Key::Tab), None);
        assert_eq!(term.line.text, "/help ");
    }

    #[test]
    fn enter_on_the_menu_runs_the_selected_command() {
        let mut term = quiet();
        type_text(&mut term, "/he");
        term.on_key(Key::Down);
        assert_eq!(
            term.on_key(Key::Enter),
            Some(Event::Line("/hello".to_string()))
        );
    }

    #[test]
    fn escape_hides_the_menu_until_the_next_edit() {
        let mut term = quiet();
        type_text(&mut term, "/he");
        term.on_key(Key::Escape);
        assert!(!term.frame().iter().any(|line| line.contains("/hello")));
        type_text(&mut term, "l");
        assert!(term.frame().iter().any(|line| line.contains("/hello")));
    }

    #[test]
    fn up_recalls_the_previous_submission() {
        let mut term = quiet();
        type_text(&mut term, "one");
        term.on_key(Key::Enter);
        term.on_key(Key::Up);
        assert_eq!(term.line.text, "one");
        term.on_key(Key::Down);
        assert_eq!(term.line.text, "");
    }

    #[test]
    fn recalled_commands_do_not_trap_the_arrows_in_the_menu() {
        let mut term = quiet();
        type_text(&mut term, "one");
        term.on_key(Key::Enter);
        type_text(&mut term, "/hello");
        term.on_key(Key::Escape);
        term.on_key(Key::Enter);
        term.on_key(Key::Up);
        assert_eq!(term.line.text, "/hello");
        term.on_key(Key::Up);
        assert_eq!(term.line.text, "one");
        term.on_key(Key::Down);
        assert_eq!(term.line.text, "/hello");
        term.on_key(Key::Down);
        assert_eq!(term.line.text, "");
    }

    #[test]
    fn interrupt_while_busy_aborts_and_keeps_the_typed_text() {
        let mut term = quiet();
        busy(&mut term, "Thinking");
        type_text(&mut term, "next");
        assert_eq!(term.on_key(Key::Interrupt), Some(Event::Interrupt));
        assert_eq!(term.line.text, "next");
        assert_eq!(term.on_key(Key::Escape), Some(Event::Interrupt));
    }

    #[test]
    fn a_second_interrupt_while_busy_asks_to_exit_once_the_turn_ends() {
        let mut term = full(60, 12);
        busy(&mut term, "Thinking");
        assert_eq!(term.on_key(Key::Interrupt), Some(Event::Interrupt));
        assert!(!term.quit);
        assert!(term.frame().iter().any(|row| row.contains("ctrl+c again")));
        assert_eq!(term.on_key(Key::Interrupt), Some(Event::Interrupt));
        assert!(term.quit);
    }

    #[test]
    fn a_line_typed_while_busy_is_returned_for_queueing() {
        let mut term = quiet();
        busy(&mut term, "Thinking");
        type_text(&mut term, "later");
        assert_eq!(
            term.on_key(Key::Enter),
            Some(Event::Line("later".to_string()))
        );
    }

    #[test]
    fn interrupt_when_idle_clears_text_then_exits() {
        let mut term = quiet();
        type_text(&mut term, "x");
        assert_eq!(term.on_key(Key::Interrupt), None);
        assert_eq!(term.line.text, "");
        assert_eq!(term.on_key(Key::Interrupt), Some(Event::Eof));
    }

    #[test]
    fn end_of_input_exits_only_on_an_empty_idle_line() {
        let mut term = quiet();
        type_text(&mut term, "x");
        assert_eq!(term.on_key(Key::Eof), None);
        term.line = Line::default();
        assert_eq!(term.on_key(Key::Eof), Some(Event::Eof));
        busy(&mut term, "Thinking");
        assert_eq!(term.on_key(Key::Eof), None);
    }

    fn full(columns: usize, rows: usize) -> Terminal<Vec<u8>> {
        let mut term = Terminal::new(Vec::new(), menu(), true);
        term.screen = Screen::new(columns, rows);
        term.theme = Theme::new(Level::Plain);
        term
    }

    fn box_top(term: &Terminal<Vec<u8>>) -> Option<usize> {
        term.frame().iter().position(|line| line.starts_with('╭'))
    }

    #[test]
    fn input_box_and_footer_fill_the_last_rows() {
        let term = full(60, 12);
        let frame = term.frame();
        assert_eq!(frame.len(), 12);
        assert_eq!(box_top(&term), Some(8));
        assert!(frame[11].contains("/ for commands"));
    }

    #[test]
    fn menu_opens_over_the_history_without_moving_the_input_box() {
        let mut term = full(60, 12);
        term.put("one\ntwo").expect("put");
        type_text(&mut term, "/he");
        let frame = term.frame();
        assert_eq!(box_top(&term), Some(8));
        assert!(frame[6].contains("/help") && frame[7].contains("/hello"));
        assert!(frame[5].starts_with('─'));
        assert_eq!(frame[0], "one");
    }

    #[test]
    fn history_follows_the_newest_rows_until_scrolled_back() {
        let mut term = full(60, 12);
        for row in 0..20 {
            term.put(&format!("row {row}")).expect("put");
        }
        assert_eq!(term.frame()[5], "row 19");
        term.on_key(Key::WheelUp);
        assert_eq!(term.frame()[5], "row 16");
        assert!(term.frame()[6].contains("3 rows below"));
        term.put("late").expect("put");
        assert_eq!(term.frame()[5], "row 16");
        term.on_key(Key::PageDown);
        assert_eq!(term.frame()[5], "late");
    }

    #[test]
    fn scrolling_stops_at_the_first_row_and_submitting_follows_again() {
        let mut term = full(60, 12);
        for row in 0..20 {
            term.put(&format!("row {row}")).expect("put");
        }
        for _ in 0..9 {
            term.on_key(Key::PageUp);
        }
        assert_eq!(term.frame()[0], "row 0");
        type_text(&mut term, "go");
        term.on_key(Key::Enter);
        assert_eq!(term.frame()[5], "row 19");
    }

    #[test]
    fn clear_empties_the_history_and_follows_the_bottom_again() {
        let mut term = full(60, 12);
        for row in 0..20 {
            term.put(&format!("row {row}")).expect("put");
        }
        term.on_key(Key::WheelUp);
        term.clear().expect("clear");
        term.put("fresh").expect("put");
        assert_eq!(term.frame()[0], "fresh");
        assert!(!term.frame().iter().any(|line| line.contains("row ")));
        assert_eq!(term.scroll, 0);
    }

    #[test]
    fn dragging_selects_rows_and_release_copies_them() {
        let mut term = full(60, 12);
        term.put("hello world\nsecond row").expect("put");
        term.on_key(Key::Press(0, 8));
        term.on_key(Key::Drag(1, 7));
        assert_eq!(term.frame()[0], "hello \x1b[0m\x1b[7mworld\x1b[0m");
        assert_eq!(term.frame()[1], "\x1b[0m\x1b[7msecond\x1b[0m row");
        term.on_key(Key::Release(1, 7));
        assert_eq!(term.outbox, clipboard::osc52("world\nsecond"));
        assert!(
            term.frame()
                .iter()
                .any(|row| row.contains("Copied 12 characters"))
        );
        type_text(&mut term, "x");
        assert_eq!(term.frame()[0], "hello world");
    }

    #[test]
    fn release_ends_the_selection_even_without_drag_reports() {
        let mut term = full(60, 12);
        term.put("hello world\nsecond row\nthird").expect("put");
        term.on_key(Key::Press(0, 8));
        term.on_key(Key::Drag(0, 10));
        term.on_key(Key::Unknown);
        term.on_key(Key::Release(2, 6));
        assert_eq!(term.outbox, clipboard::osc52("world\nsecond row\nthird"));
    }

    #[test]
    fn dragging_backwards_copies_the_same_text_and_a_click_copies_nothing() {
        let mut term = full(60, 12);
        term.put("hello world").expect("put");
        term.on_key(Key::Press(0, 12));
        term.on_key(Key::Drag(0, 8));
        term.on_key(Key::Release(0, 8));
        assert_eq!(term.outbox, clipboard::osc52("world"));
        term.outbox.clear();
        term.on_key(Key::Press(0, 5));
        term.on_key(Key::Release(0, 5));
        assert_eq!(term.outbox, "");
        assert_eq!(term.selection, None);
    }

    #[test]
    fn text_in_an_open_panel_can_be_selected_and_copied() {
        let mut term = full(60, 12);
        term.dialog = Some(Dialog::panel("Status", &["Model     alpha".to_string()]));
        let row = term
            .frame()
            .iter()
            .position(|line| line.contains("alpha"))
            .unwrap();
        let line = &term.frame()[row];
        let column = line[..line.find("alpha").unwrap()].chars().count();
        term.selected(&Key::Press(row, column + 2));
        term.selected(&Key::Release(row, column + 6));
        assert_eq!(term.outbox, clipboard::osc52("alpha"));
    }

    #[test]
    fn a_running_observer_shows_above_the_status_and_leaves_when_done() {
        let mut term = full(60, 12);
        let names = Arc::new(std::sync::Mutex::new(vec![(
            "observer".to_string(),
            Vec::new(),
        )]));
        let probe = Arc::clone(&names);
        term.set_observing(Arc::new(move || probe.lock().unwrap().clone()));
        assert!(
            term.frame()
                .iter()
                .any(|row| row == "◉ Observer reviewing…")
        );
        let lines: Vec<String> = (1..=7).map(|n| format!("step {n}")).collect();
        *names.lock().unwrap() = vec![("critic".into(), lines)];
        assert!(
            term.frame()
                .iter()
                .any(|row| row == "◉ Observer · critic reviewing…")
        );
        assert!(term.frame().iter().any(|row| row == "  ⎿  step 3"));
        assert!(term.frame().iter().any(|row| row == "     step 7"));
        assert!(!term.frame().iter().any(|row| row.contains("step 2")));
        names.lock().unwrap().clear();
        assert!(!term.frame().iter().any(|row| row.contains("Observer")));
    }

    #[test]
    fn the_live_rows_follow_short_content_and_the_input_stays_at_the_bottom() {
        let mut term = full(60, 20);
        term.put("one\ntwo").expect("put");
        busy(&mut term, "Thinking");
        let frame = term.frame();
        let status = frame
            .iter()
            .position(|row| row.contains("Working…"))
            .unwrap();
        assert_eq!(status, 3, "{frame:?}");
        assert_eq!(box_top(&term), Some(16));
    }

    #[test]
    fn a_running_thought_shows_only_its_last_rows_then_folds() {
        let mut term = full(60, 30);
        term.keys = Some(std::sync::mpsc::channel().1);
        let text: String = (1..=9).map(|n| format!("idea {n}\n")).collect();
        term.stream(&text, true).expect("stream");
        let frame = term.frame();
        assert!(frame.iter().any(|row| row.contains("Thinking…")));
        assert!(frame.iter().any(|row| row.contains("idea 5")));
        assert!(frame.iter().any(|row| row.contains("idea 9")));
        assert!(!frame.iter().any(|row| row.contains("idea 4")), "{frame:?}");
        term.end_stream().expect("end");
        term.on_key(Key::Expand);
        assert!(term.transcript.iter().any(|row| row.contains("idea 1")));
    }

    #[test]
    fn each_result_lands_under_its_own_call() {
        let mut term = full(60, 30);
        term.keys = Some(std::sync::mpsc::channel().1);
        term.print_call("git_status", "status call").expect("call");
        term.print_call("git_log", "log call").expect("call");
        term.attach_result("git_status", "status out", "status out\nmore")
            .expect("result");
        term.attach_result("git_log", "log out", "log out")
            .expect("result");
        let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
        let at = |text: &str| rows.iter().position(|row| row.contains(text)).unwrap();
        assert_eq!(at("status out"), at("status call") + 1);
        assert_eq!(at("log out"), at("log call") + 1);
        assert_eq!(term.folds[0].at, at("status out"));
    }

    #[test]
    fn rows_wider_than_the_screen_are_folded_into_the_history() {
        let mut term = full(10, 12);
        term.put(&"x".repeat(25)).expect("put");
        assert_eq!(term.transcript.len(), 4);
    }

    fn answered_away(
        name: &str,
        answer: Answer,
    ) -> (Terminal<Vec<u8>>, Sender<Key>, std::thread::JoinHandle<()>) {
        let root = std::env::temp_dir().join(format!("ui-away-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut term = full(60, 12);
        let (keys, received) = mpsc::channel::<Key>();
        term.keys = Some(received);
        term.set_presence(Presence::open(&root, "/work", ""));
        let replier = std::thread::spawn(move || {
            loop {
                let listed = presence::sessions(&root);
                if let Some(asked) = listed.first().and_then(|s| s.asked.clone()) {
                    presence::reply(&root, &listed[0].id, asked.id, &answer).unwrap();
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        (term, keys, replier)
    }

    #[test]
    fn a_choice_can_be_answered_from_another_device() {
        let (mut term, _keys, replier) = answered_away("choose", Answer::Picks(vec![1]));
        assert_eq!(
            term.choose("Allow?", &["bash ls"], &["Yes", "No"]),
            Ok(Some(1))
        );
        replier.join().unwrap();
        assert!(term.dialog.is_none());
        assert_eq!(
            term.presence().and_then(|p| p.session().asked.clone()),
            None
        );
    }

    #[test]
    fn a_question_can_be_answered_with_text_from_another_device() {
        let (mut term, _keys, replier) = answered_away("ask", Answer::Text("use main".into()));
        let answer = term.ask("Which branch?", &["dev", "main"], &["", ""], false);
        replier.join().unwrap();
        assert_eq!(answer, Ok(Some(vec!["use main".to_string()])));
    }

    #[test]
    fn dialog_covers_the_input_box_at_the_bottom() {
        let mut term = full(60, 12);
        term.dialog = Some(Dialog::new("Proceed?", &[], &["Yes", "No"]));
        let frame = term.frame();
        assert!(frame[11].contains("esc to cancel"));
        assert!(!frame.iter().any(|line| line.contains("/ for commands")));
    }

    #[test]
    fn busy_terminal_shows_the_label_and_the_input_box() {
        let mut term = quiet();
        busy(&mut term, "Running read_file");
        let lines = term.frame();
        assert!(lines.iter().any(|line| line.contains("Running read_file…")));
        assert!(lines.iter().any(|line| line.contains("esc to interrupt")));
        assert!(lines.iter().any(|line| line.contains("type to queue")));
    }

    #[test]
    fn busy_status_uses_the_in_progress_task_name() {
        let mut term = quiet();
        term.set_tasks(vec![TodoLine {
            content: "Write tests".to_string(),
            status: TodoStatus::InProgress,
        }]);
        busy(&mut term, "Thinking");
        assert!(
            term.frame()
                .iter()
                .any(|line| line.contains("Write tests…"))
        );
    }

    #[test]
    fn the_task_list_hangs_under_the_status_while_busy() {
        let mut term = full(60, 14);
        let task = |content: &str, status| TodoLine {
            content: content.to_string(),
            status,
        };
        term.set_tasks(vec![
            task("Read files", TodoStatus::Completed),
            task("Edit files", TodoStatus::InProgress),
            task("Summarize", TodoStatus::Pending),
        ]);
        assert!(!term.frame().iter().any(|line| line.contains("Summarize")));
        busy(&mut term, "Thinking");
        let frame = term.frame();
        let status = frame.iter().position(|line| line.contains("Edit files…"));
        let first = frame.iter().position(|line| line == "  ⎿  ☒ Read files");
        assert_eq!(status.map(|at| at + 1), first);
        assert!(frame.iter().any(|line| line == "     ☐ Summarize"));
    }

    #[test]
    fn ctrl_o_expands_the_last_folded_output_in_place() {
        let mut term = full(60, 20);
        term.print("call").expect("print");
        term.attach_folded("short", "one\ntwo\nthree")
            .expect("attach");
        term.print("after").expect("print");
        term.on_key(Key::Expand);
        let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
        assert_eq!(rows, ["", "call", "one", "two", "three", "", "after"]);
        term.on_key(Key::Expand);
        assert_eq!(term.transcript.len(), 7);
        assert!(term.flash.is_some());
    }

    #[test]
    fn a_click_on_a_folded_result_expands_it_and_keeps_later_folds_in_place() {
        let mut term = full(60, 20);
        term.attach_folded("first", "a\nb").expect("attach");
        term.attach_folded("second", "c\nd").expect("attach");
        term.on_key(Key::Press(0, 4));
        term.on_key(Key::Release(0, 5));
        let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
        assert_eq!(rows, ["a", "b", "second"]);
        assert_eq!(term.selection, None);
        assert_eq!(term.outbox, "");
        term.on_key(Key::Expand);
        let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
        assert_eq!(rows, ["a", "b", "c", "d"]);
    }

    #[test]
    fn a_finished_thought_folds_into_one_line_that_expands() {
        let mut term = full(60, 20);
        term.keys = Some(std::sync::mpsc::channel().1);
        term.stream("plan the work\nthen act\n", true)
            .expect("stream");
        term.stream("Done.", false).expect("stream");
        term.end_stream().expect("end");
        let shown = term.transcript.join("\n");
        assert!(
            shown.contains("∴ Thought for 0s (click or ctrl+o to expand)"),
            "{shown}"
        );
        assert!(!shown.contains("plan the work"), "{shown}");
        term.on_key(Key::Expand);
        let shown = term.transcript.join("\n");
        assert!(
            shown.contains("plan the work") && shown.contains("then act"),
            "{shown}"
        );
        assert!(shown.contains("Done."), "{shown}");
    }

    #[test]
    fn wrapped_rows_hang_under_their_marker() {
        let mut term = full(22, 12);
        term.put("  ⎿  abcdefghijklmnopqrstuvwxyz").expect("put");
        let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
        assert_eq!(rows, ["  ⎿  abcdefghijklmno\x1b[0m", "     pqrstuvwxyz"]);
    }

    #[test]
    fn unfinished_streamed_line_is_shown_in_the_live_region() {
        let mut term = quiet();
        term.stream("hello", false).expect("stream");
        busy(&mut term, "Thinking");
        assert!(term.frame().iter().any(|line| line == "⏺ hello"));
    }

    #[test]
    fn streamed_text_is_committed_by_line_with_markdown() {
        let mut term = quiet();
        term.stream("Hello **x**\nnext", false).expect("stream");
        term.end_stream().expect("end");
        assert_eq!(output(&term), "\n⏺ Hello x\n  next\n");
    }

    #[test]
    fn streamed_thoughts_are_marked_and_indented() {
        let mut term = quiet();
        term.stream("hmm\n", true).expect("stream");
        term.end_stream().expect("end");
        assert_eq!(output(&term), "\n✻ Thinking…\n  hmm\n");
    }

    #[test]
    fn print_adds_a_blank_line_above_and_closes_the_stream() {
        let mut term = quiet();
        term.stream("open", false).expect("stream");
        term.print("block").expect("print");
        assert_eq!(output(&term), "\n⏺ open\n\nblock\n");
    }

    #[test]
    fn attach_hangs_the_text_under_the_last_line() {
        let mut term = quiet();
        term.print("call").expect("print");
        term.attach("result").expect("attach");
        assert_eq!(output(&term), "\ncall\nresult\n");
    }

    #[test]
    fn without_a_terminal_there_is_no_dialog_and_no_answer() {
        let mut term = quiet();
        assert_eq!(term.choose("Pick", &["a"], &["one"]).expect("choose"), None);
        assert!(!term.confirm("Run it?", &["ls"]).expect("confirm"));
        assert_eq!(term.poll_event().expect("event"), Event::Eof);
    }

    #[test]
    fn plain_answers_skip_blank_lines_and_trim() {
        let mut input: &[u8] = b"\n  hi  \r\nrest";
        assert_eq!(
            plain_answer(&mut input).expect("first"),
            Some("hi".to_string())
        );
        assert_eq!(
            plain_answer(&mut input).expect("second"),
            Some("rest".to_string())
        );
        assert_eq!(plain_answer(&mut input).expect("end"), None);
    }

    fn image() -> Result<Option<Image>, String> {
        Ok(Some(Image {
            media_type: "image/png",
            bytes: vec![1],
        }))
    }

    #[test]
    fn long_pastes_collapse_and_are_sent_in_full_but_echoed_short() {
        let mut term = quiet();
        term.on_key(Key::Paste("a\nb\nc\nd".into()));
        assert_eq!(term.line.text, "[Pasted text #1 +3 lines]");
        let event = term.on_key(Key::Enter);
        assert_eq!(event, Some(Event::Line("a\nb\nc\nd".into())));
        term.echo("a\nb\nc\nd").unwrap();
        assert!(output(&term).contains("❯ [Pasted text #1 +3 lines]"));
    }

    #[test]
    fn ctrl_v_attaches_a_clipboard_image_sent_with_the_line() {
        let mut term = quiet();
        term.on_key(Key::PasteImage);
        assert_eq!(term.flash.as_ref().map(|f| f.0.as_str()), Some(NO_IMAGE));
        term.clipboard_image = image;
        type_text(&mut term, "see ");
        term.on_key(Key::PasteImage);
        assert_eq!(term.line.text, "see [Image #1]");
        assert_eq!(
            term.on_key(Key::Enter),
            Some(Event::Line("see [Image #1]".into()))
        );
        assert_eq!(term.take_images().len(), 1);
        assert!(term.take_images().is_empty());
    }

    #[test]
    fn double_escape_rewinds_when_empty_and_clears_typed_text() {
        let mut term = quiet();
        assert_eq!(term.on_key(Key::Escape), None);
        assert_eq!(term.on_key(Key::Escape), Some(Event::Rewind));
        type_text(&mut term, "draft");
        assert_eq!(term.on_key(Key::Escape), None);
        assert_eq!(term.on_key(Key::Escape), None);
        assert_eq!(term.line.text, "");
    }

    #[test]
    fn shift_tab_cycles_the_mode() {
        let mut term = quiet();
        assert_eq!(
            term.on_key(Key::BackTab),
            Some(Event::CycleMode(Mode::AcceptEdits))
        );
        assert!(term.footer().contains("accept edits on"));
        assert_eq!(
            term.on_key(Key::BackTab),
            Some(Event::CycleMode(Mode::Plan))
        );
        assert!(term.footer().contains("plan mode on"));
        assert_eq!(
            term.on_key(Key::BackTab),
            Some(Event::CycleMode(Mode::Bypass))
        );
        assert!(term.footer().contains("bypass permissions on"));
        assert_eq!(
            term.on_key(Key::BackTab),
            Some(Event::CycleMode(Mode::Default))
        );
        assert!(!term.footer().contains("shift+tab to cycle"));
    }

    #[test]
    fn up_while_busy_takes_back_the_last_queued_message() {
        let mut term = quiet();
        busy(&mut term, "Thinking");
        term.queued = vec!["one".into(), "two".into()];
        assert_eq!(term.on_key(Key::Up), Some(Event::Unqueue));
        assert_eq!(term.line.text, "two");
        assert_eq!(term.queued, vec!["one".to_string()]);
    }

    #[test]
    fn queued_messages_are_listed_above_the_input_box() {
        let mut term = full(60, 12);
        busy(&mut term, "Thinking");
        term.queued = vec!["run the tests".into()];
        assert!(
            term.frame()
                .iter()
                .any(|row| row.contains("⏵ queued · run the tests"))
        );
    }

    #[test]
    fn at_sign_menu_inserts_the_file_without_sending() {
        let mut term = quiet();
        term.set_files(vec!["src/main.rs".into(), "README.md".into()]);
        type_text(&mut term, "read @mai");
        assert_eq!(term.on_key(Key::Enter), None);
        assert_eq!(term.line.text, "read @src/main.rs ");
    }

    #[test]
    fn command_arguments_are_offered_and_enter_sends_them() {
        let mut term = quiet();
        let entry = MenuEntry {
            name: "qwen3".into(),
            description: String::new(),
        };
        term.set_arguments(vec![("model".into(), vec![entry])]);
        type_text(&mut term, "/model q");
        assert_eq!(
            term.on_key(Key::Enter),
            Some(Event::Line("/model qwen3".into()))
        );
    }

    #[test]
    fn notifications_ring_only_when_the_terminal_lost_focus() {
        let mut term = quiet();
        term.notify = true;
        term.notify("done");
        assert!(term.outbox.is_empty());
        term.on_key(Key::FocusOut);
        term.notify("done");
        assert_eq!(term.outbox, "\x1b]9;done\x07\x07");
    }

    #[test]
    fn echo_marks_the_first_row_and_indents_the_rest() {
        let theme = Theme::new(Level::Plain);
        assert_eq!(echo_text(&theme, "a\nb", 10), "❯ a\n  b");
    }

    #[test]
    fn editor_rows_report_where_the_cursor_is() {
        let line = Line {
            text: "abc".to_string(),
            cursor: 1,
        };
        assert_eq!(
            editor_rows(&line, 20),
            (vec!["abc".to_string()], Some((0, 1)))
        );
        let second = Line::of("ab\ncd");
        assert_eq!(editor_rows(&second, 20).1, Some((1, 2)));
    }

    #[test]
    fn input_box_keeps_only_the_last_rows() {
        let text = "x\n".repeat(20);
        let line = Line::of(&text);
        let (rows, at) = editor_rows(&line, 20);
        assert_eq!(rows.len(), INPUT_ROWS);
        assert_eq!(at, Some((INPUT_ROWS - 1, 0)));
    }

    #[test]
    fn real_cursor_sits_in_the_input_box_and_hides_under_a_dialog() {
        let mut term = full(60, 12);
        type_text(&mut term, "hi");
        assert_eq!(term.cursor(), Some((9, 6)));
        term.dialog = Some(Dialog::new("Proceed?", &[], &["Yes"]));
        assert_eq!(term.cursor(), None);
    }

    #[test]
    fn selected_menu_row_has_a_pointer_not_only_a_colour() {
        let mut term = full(60, 12);
        type_text(&mut term, "/he");
        term.on_key(Key::Down);
        let frame = term.frame();
        assert!(frame[6].starts_with("  /help"));
        assert!(frame[7].starts_with("❯ /hello"));
    }

    #[test]
    fn overlays_open_row_by_row_and_reduced_motion_shows_them_at_once() {
        let mut term = full(60, 12);
        type_text(&mut term, "/he");
        term.reveal = Some(Instant::now());
        assert!(!term.frame().iter().any(|line| line.contains("/hello")));
        term.reveal = Instant::now().checked_sub(REVEAL);
        assert!(term.frame().iter().any(|line| line.contains("/hello")));
        term.reveal = None;
        assert!(term.frame().iter().any(|line| line.contains("/hello")));
    }

    #[test]
    fn status_shines_only_when_motion_is_on() {
        let mut term = full(60, 12);
        term.theme = Theme::new(Level::Ansi16);
        let still = Duration::from_millis(0);
        term.motion = false;
        assert_eq!(term.shine("abc", still), term.theme.accent("abc"));
        term.motion = true;
        assert!(term.shine("abcdef", still).contains("\x1b[1m"));
        assert_eq!(theme::strip(&term.shine("abcdef", still)), "abcdef");
    }

    #[test]
    fn a_running_subagent_shows_its_latest_steps_above_the_status() {
        let mut term = full(60, 12);
        term.agent_start("Explore code").expect("start");
        term.agent_step("Explore code", "read_file(a.txt)")
            .expect("step");
        let frame = term.frame();
        let head = frame
            .iter()
            .position(|line| line.starts_with("✻ Explore code"));
        let step = frame
            .iter()
            .position(|line| line == "  ⎿  read_file(a.txt)");
        assert_eq!(head.map(|at| at + 1), step);
        assert_eq!(
            term.agent_done().as_deref(),
            Some("Done (1 tool use · 0 tokens · 0s)")
        );
        assert!(!term.frame().iter().any(|line| line.contains("read_file")));
    }

    #[test]
    fn spinner_advances_every_frame() {
        assert_eq!(spinner_frame(Duration::from_millis(0)), "·");
        assert_eq!(spinner_frame(Duration::from_millis(130)), "✢");
        assert_eq!(spinner_frame(Duration::from_millis(1200)), "·");
    }
}
