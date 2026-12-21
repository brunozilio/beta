use super::asks::Asks;
use super::events::Followers;
use super::ops::{self, Op};
use super::{Ui, lock};
use remote::audit::By;
use remote::{Phone, Seat};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use ui::board::Background;
use ui::editor::{History, MenuEntry};
use ui::keys::{Key, KeyParser};
use ui::mention::Symbols;
use ui::terminal::Terminal;
use ui::theme::Theme;

pub type Outlet<W> = Box<dyn Fn(u64) -> W + Send + Sync>;
pub type Board = Box<dyn Fn(Option<u64>) -> Box<dyn Background> + Send + Sync>;

#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub menu: Vec<MenuEntry>,
    pub arguments: Vec<(String, Vec<MenuEntry>)>,
    pub files: Vec<String>,
    pub agents: Vec<MenuEntry>,
    pub skills: Vec<MenuEntry>,
    pub symbols: Symbols,
    pub modes: Vec<(String, String)>,
    pub mode: usize,
    pub queued: Vec<String>,
    pub suggestion: String,
    pub title: String,
    pub hint: String,
    pub model: String,
}

pub struct Passing {
    pub at: usize,
    pub marks: Vec<(Option<u64>, usize)>,
}

#[derive(Default)]
pub struct Stage {
    pub ops: Vec<Op>,
    pub passing: Option<Passing>,
    pub settings: Settings,
}

impl Stage {
    pub fn record(&mut self, op: Op) {
        if op == Op::Clear {
            self.ops.retain(|kept| matches!(kept, Op::Welcome(_)));
            self.passing = None;
            return;
        }
        if let Some(last) = self.ops.last_mut()
            && last.absorb(&op)
        {
            return;
        }
        self.ops.push(op);
    }
}

pub struct Mirror<W: Write> {
    pub phone: u64,
    pub ui: Ui<W>,
    pub gone: Arc<AtomicBool>,
    pub seat: Option<Seat>,
    keys: Sender<Key>,
    parser: Arc<Mutex<KeyParser>>,
    ready: Arc<AtomicBool>,
}

impl<W: Write> Clone for Mirror<W> {
    fn clone(&self) -> Self {
        Mirror {
            phone: self.phone,
            ui: Arc::clone(&self.ui),
            gone: Arc::clone(&self.gone),
            seat: self.seat.clone(),
            keys: self.keys.clone(),
            parser: Arc::clone(&self.parser),
            ready: Arc::clone(&self.ready),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    Mode(String),
    Cancel,
}

pub struct Mirrors<W: Write> {
    pub stage: Mutex<Stage>,
    pub said: Mutex<Vec<(String, By)>>,
    list: Mutex<Vec<Mirror<W>>>,
    wiring: OnceLock<(Outlet<W>, Board)>,
    history: OnceLock<PathBuf>,
    pub followers: Followers,
    pub orders: Mutex<Vec<Order>>,
    draft: Mutex<String>,
    pub asks: Asks,
}

impl<W: Write> Default for Mirrors<W> {
    fn default() -> Self {
        Mirrors {
            stage: Mutex::new(Stage::default()),
            said: Mutex::new(Vec::new()),
            list: Mutex::new(Vec::new()),
            wiring: OnceLock::new(),
            history: OnceLock::new(),
            followers: Followers::default(),
            orders: Mutex::new(Vec::new()),
            draft: Mutex::default(),
            asks: Asks::default(),
        }
    }
}

impl<W: Write + Send + 'static> Mirrors<W> {
    pub fn wire(&self, outlet: Outlet<W>, board: Board) {
        let _ = self.wiring.set((outlet, board));
    }

    pub fn remember_in(&self, history: PathBuf) {
        let _ = self.history.set(history);
    }

    pub fn ready(&self) -> Vec<Mirror<W>> {
        let list = lock(&self.list);
        let ready = list.iter().filter(|each| each.ready.load(Ordering::SeqCst));
        ready.cloned().collect()
    }

    pub fn find(&self, phone: u64) -> Option<Mirror<W>> {
        self.ready().into_iter().find(|each| each.phone == phone)
    }

    fn listed(&self, phone: u64) -> Option<Mirror<W>> {
        let list = lock(&self.list);
        list.iter().find(|each| each.phone == phone).cloned()
    }

    pub fn heard(self: &Arc<Self>, event: Phone) {
        match event {
            Phone::Joined {
                phone,
                seat,
                columns,
                rows,
            } => self.join(phone, seat, (columns, rows)),
            Phone::Resized {
                phone,
                columns,
                rows,
            } => self.send(phone, vec![Key::Resize { columns, rows }]),
            Phone::Typed { phone, keys } => {
                if let Some(mirror) = self.listed(phone) {
                    for key in lock(&mirror.parser).feed_whole(keys.as_bytes()) {
                        let _ = mirror.keys.send(key);
                    }
                }
            }
            Phone::Following { phone } => {
                let stage = lock(&self.stage);
                self.followers.join(phone, &stage.ops, &stage.settings);
            }
            Phone::Replied { phone, id, reply } => self.followers.replied(id, (phone, reply)),
            Phone::Moded { mode } => lock(&self.orders).push(Order::Mode(mode)),
            Phone::Cancelled => lock(&self.orders).push(Order::Cancel),
            Phone::Answered { phone, answer } => self.asks.heard(phone, answer),
            Phone::Left { phone } => {
                self.followers.leave(phone);
                let mut list = lock(&self.list);
                for each in list.iter().filter(|each| each.phone == phone) {
                    each.gone.store(true, Ordering::SeqCst);
                    self.keep_draft(each);
                }
                list.retain(|each| each.phone != phone);
            }
            Phone::Said { text, by } => {
                let by = by.unwrap_or_else(|| By::owner("terminal"));
                lock(&self.said).push((text, by));
            }
        }
    }

    fn send(&self, phone: u64, keys: Vec<Key>) {
        if let Some(mirror) = self.listed(phone) {
            for key in keys {
                let _ = mirror.keys.send(key);
            }
        }
    }

    fn join(self: &Arc<Self>, phone: u64, seat: Option<Seat>, (columns, rows): (usize, usize)) {
        if self.listed(phone).is_some() {
            return self.send(phone, vec![Key::Resize { columns, rows }]);
        }
        let Some((outlet, board)) = self.wiring.get() else {
            return;
        };
        let (keys, receiver) = mpsc::channel();
        let mut term = Terminal::mirror(outlet(phone), columns, rows, receiver);
        term.set_background(board(Some(phone)));
        if let Some(seat) = &seat {
            let history = self.history.get().cloned().map(History::open);
            term.seat(Theme::named(&seat.level, &seat.shade), history);
            if seat.echoes {
                term.echoed();
            }
        }
        let mirror = Mirror {
            phone,
            ui: Arc::new(Mutex::new(term)),
            gone: Arc::new(AtomicBool::new(false)),
            seat,
            keys,
            parser: Arc::new(Mutex::new(KeyParser::new())),
            ready: Arc::new(AtomicBool::new(false)),
        };
        lock(&self.list).push(mirror.clone());
        let mirrors = Arc::clone(self);
        thread::spawn(move || mirrors.show(&mirror));
    }

    fn keep_draft(&self, mirror: &Mirror<W>) {
        if let (true, Ok(term)) = (holds(mirror), mirror.ui.try_lock()) {
            *lock(&self.draft) = term.line().to_string();
        }
    }

    fn show(&self, mirror: &Mirror<W>) {
        let mut stage = lock(&self.stage);
        let mut term = lock(&mirror.ui);
        term.hold();
        let split = stage
            .passing
            .as_ref()
            .map_or(stage.ops.len(), |each| each.at);
        for op in &stage.ops[..split] {
            let _ = ops::apply(&mut term, op);
        }
        let mark = term.mark();
        if let Some(passing) = stage.passing.as_mut() {
            passing.marks.push((Some(mirror.phone), mark));
        }
        for op in &stage.ops[split..] {
            let _ = ops::apply(&mut term, op);
        }
        settle(&mut term, &stage.settings);
        if holds(mirror) {
            term.set_line(&std::mem::take(&mut *lock(&self.draft)));
        }
        let _ = term.release();
        mirror.ready.store(true, Ordering::SeqCst);
    }
}

fn holds<W: Write>(mirror: &Mirror<W>) -> bool {
    mirror.seat.as_ref().is_some_and(|seat| seat.holds)
}

fn settle<W: Write>(term: &mut Terminal<W>, settings: &Settings) {
    term.set_modes(settings.modes.clone());
    term.set_mode(settings.mode);
    term.set_menu(settings.menu.clone());
    term.set_arguments(settings.arguments.clone());
    term.set_files(settings.files.clone());
    term.set_mentions(settings.agents.clone(), settings.skills.clone());
    term.set_symbols(settings.symbols.clone());
    term.set_hint(&settings.hint, &settings.model);
    let _ = term.set_queued(settings.queued.clone());
    let _ = term.suggest(&settings.suggestion);
    term.name(&settings.title);
}

#[cfg(test)]
mod tests;
