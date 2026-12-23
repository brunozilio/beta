use super::events;
use super::mirrors::{Board, Outlet, Settings};
use super::ops::{self, Op};
use super::{Screen, Ui, lock};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use toolbox::figures::{format_tokens, percent};
use ui::editor::MenuEntry;
use ui::mention::Symbols;
use ui::terminal::{Event, Terminal};

pub type View<W> = (Option<u64>, Ui<W>, Arc<AtomicBool>);

pub fn context(used: u64, window: u64) -> String {
    if used == 0 || window == 0 {
        return String::new();
    }
    format!("{} ({})", format_tokens(used), percent(used, window))
}

type Change<'a, W> = &'a dyn Fn(&mut Terminal<W>) -> Result<(), String>;

impl<W: Write + Send + 'static> Screen<W> {
    pub fn mirror(&self, outlet: Outlet<W>, board: Board) {
        self.mirrors.wire(outlet, board);
        let link = self.remote.clone();
        let tell = move |phone, event| link.event(phone, event);
        self.mirrors.followers.wire(Box::new(tell));
        let mirrors = Arc::clone(&self.mirrors);
        self.remote
            .watch(Arc::new(move |event| mirrors.heard(event)));
    }

    pub fn history(&self, history: PathBuf) {
        self.mirrors.remember_in(history);
    }

    pub(super) fn views(&self) -> Vec<View<W>> {
        let main = (None, Arc::clone(&self.ui), Arc::new(AtomicBool::new(false)));
        let mirrors = self.mirrors.ready().into_iter();
        let mirrors = mirrors.map(|each| (Some(each.phone), each.ui, each.gone));
        std::iter::once(main).chain(mirrors).collect()
    }

    pub(super) fn play(&self, op: Op) -> Result<(), String> {
        let mut stage = lock(&self.mirrors.stage);
        let cleared = op == Op::Clear;
        let shown = self.across(&|term| ops::apply(term, &op));
        self.mirrors.followers.broadcast(|| events::event(&op));
        stage.record(op);
        if cleared {
            for kept in &stage.ops {
                self.across(&|term| ops::apply(term, kept))?;
                self.mirrors.followers.broadcast(|| events::event(kept));
            }
        }
        shown
    }

    fn everywhere(
        &self,
        change: Change<W>,
        keep: impl FnOnce(&mut Settings),
    ) -> Result<(), String> {
        let mut stage = lock(&self.mirrors.stage);
        keep(&mut stage.settings);
        self.mirrors.followers.settled(&stage.settings);
        self.across(change)
    }

    fn across(&self, change: Change<W>) -> Result<(), String> {
        let shown = change(&mut lock(&self.ui));
        for mirror in self.mirrors.ready() {
            let _ = change(&mut lock(&mirror.ui));
        }
        shown
    }

    pub(super) fn view(&self, who: Option<u64>) -> Ui<W> {
        let mirror = who.and_then(|phone| self.mirrors.find(phone));
        mirror.map_or_else(|| Arc::clone(&self.ui), |each| each.ui)
    }

    pub(super) fn commanding(&self) -> Ui<W> {
        self.view(*lock(&self.commanding))
    }

    pub fn command_from(&self, who: Option<u64>) {
        *lock(&self.commanding) = who;
        self.woken(false);
    }

    pub fn poll(&self, main: bool) -> Result<Option<(Option<u64>, Event)>, String> {
        if main {
            let event = lock(&self.ui).poll_event()?;
            if event != Event::Tick {
                self.heard(None, &event);
                return Ok(Some((None, event)));
            }
        }
        for mirror in self.mirrors.ready() {
            match lock(&mirror.ui).poll_event() {
                Ok(Event::Tick) | Err(_) => {}
                Ok(event) => {
                    self.heard(Some(mirror.phone), &event);
                    return Ok(Some((Some(mirror.phone), event)));
                }
            }
        }
        Ok(None)
    }

    pub fn echo(&self, text: &str) -> Result<(), String> {
        self.voiced.begin();
        self.play(Op::Echo(text.to_string()))
    }

    pub fn welcome(&self, lines: Vec<String>) -> Result<(), String> {
        self.play(Op::Welcome(lines))
    }

    pub fn print(&self, text: &str) -> Result<(), String> {
        self.play(Op::Print(text.to_string()))
    }

    pub fn prompt(&self, hint: &str, model: &str) -> Result<(), String> {
        let keep = |settings: &mut Settings| {
            settings.hint = hint.to_string();
            settings.model = model.to_string();
        };
        self.everywhere(&|term| term.prompt(hint, model), keep)
    }

    pub fn name(&self, title: &str) {
        let change = |term: &mut Terminal<W>| {
            term.name(title);
            Ok(())
        };
        let _ = self.everywhere(&change, |settings| settings.title = title.to_string());
    }

    pub fn measure(&self, window: u64) {
        self.window.store(window, Ordering::SeqCst);
    }

    pub(super) fn used(&self, used: u64) -> Result<(), String> {
        let hint = context(used, self.window.load(Ordering::SeqCst));
        if hint.is_empty() {
            return Ok(());
        }
        let change = |term: &mut Terminal<W>| term.context(&hint);
        self.everywhere(&change, |settings| settings.hint.clone_from(&hint))
    }

    pub fn files(&self, files: Vec<String>) -> Result<(), String> {
        let change = |term: &mut Terminal<W>| {
            term.set_files(files.clone());
            Ok(())
        };
        self.everywhere(&change, |settings| settings.files = files.clone())
    }

    pub(super) fn mentioned(
        &self,
        agents: Vec<MenuEntry>,
        skills: Vec<MenuEntry>,
    ) -> Result<(), String> {
        let change = |term: &mut Terminal<W>| {
            term.set_mentions(agents.clone(), skills.clone());
            Ok(())
        };
        self.everywhere(&change, |settings| {
            settings.agents = agents.clone();
            settings.skills = skills.clone();
        })
    }

    pub fn symbols(&self, symbols: Symbols) -> Result<(), String> {
        let change = |term: &mut Terminal<W>| {
            term.set_symbols(symbols.clone());
            Ok(())
        };
        self.everywhere(&change, |settings| settings.symbols = symbols.clone())
    }

    pub fn modes(&self, modes: Vec<(String, String)>) -> Result<(), String> {
        let change = |term: &mut Terminal<W>| {
            term.set_modes(modes.clone());
            Ok(())
        };
        self.everywhere(&change, |settings| settings.modes = modes.clone())
    }

    pub fn moved(&self, mode: usize) -> Result<(), String> {
        self.cycle(mode);
        let change = |term: &mut Terminal<W>| {
            term.set_mode(mode);
            Ok(())
        };
        self.everywhere(&change, |settings| settings.mode = mode)
    }

    pub fn set_line(&self, who: Option<u64>, text: &str) {
        lock(&self.view(who)).set_line(text);
    }

    pub fn offer_command(&self, who: Option<u64>, request: &str, command: Option<&str>) {
        lock(&self.view(who)).offer(request, command);
    }

    pub(super) fn queue_shown(&self, queued: Vec<String>) -> Result<(), String> {
        let change = |term: &mut Terminal<W>| term.set_queued(queued.clone());
        self.everywhere(&change, |settings| settings.queued = queued.clone())
    }

    pub(super) fn suggested(&self, next: &str) -> Result<(), String> {
        let keep = |settings: &mut Settings| settings.suggestion = next.to_string();
        self.everywhere(&|term| term.suggest(next), keep)
    }

    pub(super) fn menus(
        &self,
        menu: Vec<MenuEntry>,
        arguments: Vec<(String, Vec<MenuEntry>)>,
    ) -> Result<(), String> {
        let change = |term: &mut Terminal<W>| {
            term.set_menu(menu.clone());
            term.set_arguments(arguments.clone());
            Ok(())
        };
        self.everywhere(&change, |settings| {
            settings.menu = menu.clone();
            settings.arguments = arguments.clone();
        })
    }

    pub(super) fn flash(&self, text: &str) -> Result<(), String> {
        self.everywhere(&|term| term.flash(text), |_| {})
    }
}
