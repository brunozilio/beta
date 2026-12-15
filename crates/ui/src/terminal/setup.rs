use super::tasks::Tracker;
use super::{
    FALLBACK_COLUMNS, FALLBACK_ROWS, GUTTER, PASTE_OFF, REMEMBERED_DIFFS, Stream, TITLE_RESTORE,
    Terminal,
};
use crate::attach::Attachments;
use crate::clipboard;
use crate::editor::History;
use crate::editor::Line;
use crate::editor::MenuEntry;
use crate::keys::Key;
use crate::live::Live;
use crate::mention::{Known, Symbols};
use crate::safe;
use crate::screen::LEAVE;
use crate::screen::Screen;
use crate::theme;
use crate::theme::{Level, Shade, Theme};
use crate::tty;
use std::collections::VecDeque;
use std::io;
use std::io::Write;
use std::sync::mpsc::Receiver;
use std::time::Instant;

pub type Out = Box<dyn Write + Send>;

impl Terminal<Out> {
    pub fn open(menu: Vec<MenuEntry>) -> Terminal<Out> {
        let out: Out = Box::new(io::stdout());
        let mut term = Terminal::new(out, menu, tty::interactive());
        if env_text(&sys::brand::variable("CONSOLE")).is_empty() {
            term.copy = clipboard::system;
            term.osc52 = clipboard::terminal_copies();
            term.clipboard_image = clipboard::image;
        }
        term
    }
}

fn size(interactive: bool) -> (usize, usize) {
    if interactive {
        tty::size()
    } else {
        (FALLBACK_COLUMNS, FALLBACK_ROWS)
    }
}

fn screen_for(interactive: bool) -> Screen {
    let (columns, rows) = size(interactive);
    Screen::new(columns, rows)
}

fn theme_for(interactive: bool) -> Theme {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    let level = theme::level(
        interactive,
        no_color,
        &env_text("TERM"),
        &env_text("COLORTERM"),
    );
    Theme::new(level).with_shade(theme::shade_from_colorfgbg(&env_text("COLORFGBG")))
}

impl<W: Write> Terminal<W> {
    pub fn new(out: W, menu: Vec<MenuEntry>, interactive: bool) -> Terminal<W> {
        Terminal {
            out,
            screen: screen_for(interactive),
            theme: theme_for(interactive),
            interactive,
            menu: safe::entries(menu),
            arguments: Vec::new(),
            known: Known::default(),
            symbols: Symbols::default(),
            declared: std::sync::Mutex::new(None),
            queued: Vec::new(),
            mode: 0,
            modes: Vec::new(),
            history: History::default(),
            line: Line::default(),
            undo: Default::default(),
            menu_index: 0,
            menu_dismissed: false,
            model: String::new(),
            hint: String::new(),
            suggestion: String::new(),
            drafts: Default::default(),
            transcript: Vec::new(),
            flow: Default::default(),
            live: Live::default(),
            scroll: 0,
            motion: interactive && env_text(&sys::brand::variable("REDUCED_MOTION")).is_empty(),
            reveal: None,
            selection: None,
            flash: None,
            outbox: String::new(),
            drawn: Instant::now(),
            interrupted: None,
            quit: false,
            copy: clipboard::none,
            osc52: true,
            clipboard_image: clipboard::no_image,
            attachments: Attachments::default(),
            images: Vec::new(),
            shown: None,
            escaped: None,
            turn: None,
            tasks: Vec::new(),
            running: Default::default(),
            observing: None,
            folds: Vec::new(),
            calls: Vec::new(),
            stream: Stream::default(),
            dialog: None,
            kept: None,
            closed: Default::default(),
            tracker: Tracker::default(),
            diffs: VecDeque::new(),
            keys: None,
            raw: None,
            mirror: false,
            held: false,
            farewell: String::new(),
            named: String::new(),
        }
    }

    pub fn mirror(out: W, columns: usize, rows: usize, keys: Receiver<Key>) -> Terminal<W> {
        let mut term = Terminal::new(out, Vec::new(), false);
        term.interactive = true;
        term.mirror = true;
        term.theme = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
        term.screen = Screen::new(columns, rows);
        term.motion = env_text(&sys::brand::variable("REDUCED_MOTION")).is_empty();
        term.keys = Some(keys);
        term
    }

    pub fn hold(&mut self) {
        self.held = true;
    }

    pub fn release(&mut self) -> Result<(), String> {
        self.held = false;
        self.refresh()
    }

    pub fn set_history(&mut self, history: History) {
        self.history = history;
    }

    pub fn set_arguments(&mut self, arguments: Vec<(String, Vec<MenuEntry>)>) {
        self.arguments = arguments
            .into_iter()
            .map(|(name, each)| (name, safe::entries(each)))
            .collect();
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

    pub fn set_modes(&mut self, modes: Vec<(String, String)>) {
        if !modes.is_empty() {
            let safe = |(name, footer): (String, String)| (name, safe::text(&footer));
            self.modes = modes.into_iter().map(safe).collect();
            self.mode = 0;
        }
    }

    pub fn set_queued(&mut self, queued: Vec<String>) -> Result<(), String> {
        self.queued = queued.iter().map(|text| safe::text(text)).collect();
        self.refresh()
    }

    pub fn set_files(&mut self, files: Vec<String>) {
        self.known.set_files(files);
        if let Ok(mut declared) = self.declared.lock() {
            *declared = None;
        }
    }

    pub fn set_symbols(&mut self, symbols: Symbols) {
        self.symbols = symbols;
    }

    pub fn set_mentions(&mut self, agents: Vec<MenuEntry>, skills: Vec<MenuEntry>) {
        self.known.agents = safe::entries(agents);
        self.known.skills = safe::entries(skills);
    }

    pub fn set_menu(&mut self, menu: Vec<MenuEntry>) {
        self.menu = safe::entries(menu);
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

    pub fn interactive(&self) -> bool {
        self.interactive
    }

    pub fn farewell(&mut self, text: String) {
        self.farewell = text;
    }

    pub fn name(&mut self, title: &str) {
        if !self.interactive || self.mirror {
            return;
        }
        let clean: String = title
            .chars()
            .filter(|letter| !letter.is_control())
            .collect();
        if clean == self.named {
            return;
        }
        self.outbox.push_str(&format!("\x1b]0;{clean}\x07"));
        self.named = clean;
    }
}

impl<W: Write> Drop for Terminal<W> {
    fn drop(&mut self) {
        if self.keys.is_none() || self.mirror {
            return;
        }
        let _ = self.emit(&format!("{PASTE_OFF}{LEAVE}{TITLE_RESTORE}"));
        self.raw = None;
        let left = if self.farewell.is_empty() {
            format!(
                "{}\n",
                self.transcript[self.row_of(self.flow.dumped)..].join("\n")
            )
        } else {
            safe::styled(&std::mem::take(&mut self.farewell))
        };
        let _ = self.emit(&left);
    }
}

fn env_text(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}
