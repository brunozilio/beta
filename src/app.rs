use crate::commands;
use crate::screen::{Announced, Screen, Ui, lock};
use builtin::tools::connector;
use harness::{Host, Outcome, Parts, Session};
use sdk::ports::Files;
use sdk::{Guardrail, Kind, Platform, Refusal};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::env;
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use ui::editor::MenuEntry;
use ui::terminal::{Event, Terminal};
use ui::theme::STAR;

const POLL: Duration = Duration::from_millis(8);
const INTERRUPTED: &str = "Interrupted · What should the agent do instead?";
const NO_REWIND: &str = "There is nothing to rewind.";
const COMPACTED: &str = "The older conversation was summarized; the latest answer stays as it was.";
const NOTHING_TO_COMPACT: &str = "There is nothing to compact yet.";
const REWOUND: &str =
    "Rewound: your last message is back in the box. Files it changed stay as they are.";
const HOME_VARIABLE: &str = "BETA_HOME";

pub struct App<'a, W: Write + Send> {
    pub ui: Ui<W>,
    pub screen: &'a Screen<W>,
    pub host: &'a Host<'a>,
    pub session: Session<'a>,
    pub services: connector::Shared,
    pub interactive: bool,
    pub queue: VecDeque<String>,
}

fn home() -> Result<String, String> {
    if let Ok(chosen) = env::var(HOME_VARIABLE) {
        return Ok(chosen);
    }
    let home = env::var("HOME")
        .map_err(|_| format!("set HOME or {HOME_VARIABLE} to choose where the settings live"))?;
    Ok(format!("{home}/.beta"))
}

pub fn parts(services: &connector::Shared) -> Parts {
    let mut tools = builtin::tools::all();
    tools.extend(connector::tools(services));
    Parts {
        providers: llm::registry::registry(),
        tools,
        agents: builtin::agents::all(),
        skills: builtin::skills::all(),
        modes: builtin::modes::all(),
    }
}

fn checkouts(files: &dyn Files, root: &str) -> Vec<String> {
    let root = files.real(root);
    let inside = files.list(&root).unwrap_or_default();
    let folders = inside.into_iter().filter(|each| each.folder);
    std::iter::once(root.clone())
        .chain(folders.map(|each| each.path))
        .filter(|folder| files.exists(&format!("{folder}/.git/HEAD")))
        .collect()
}

pub fn rails(files: &dyn Files, root: &str) -> Vec<Box<dyn Guardrail>> {
    let mut rails = guardrails::standard();
    rails.push(Box::new(guardrails::Worktrees {
        checkouts: checkouts(files, root),
    }));
    rails
}

pub fn run() -> Result<(), String> {
    sys::brand::detect();
    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let home = home()?;
    local::private_folder(Path::new(&home))?;
    let root = env::current_dir()
        .map_err(|error| format!("the current folder is not readable: {error}"))?;
    let machine = local::Machine::new();
    let ui = Arc::new(Mutex::new(Terminal::open(Vec::new())));
    let screen = Screen::new(Arc::clone(&ui));
    let browser = Announced {
        real: &machine.browser,
        screen: &screen,
    };
    let host = Host {
        files: &machine.files,
        shell: &machine.shell,
        front: &screen,
        http: &machine.http,
        clock: &machine.clock,
        random: &machine.random,
        browser: &browser,
        callback: &machine.callback,
        platform: Platform {
            os: env::consts::OS.to_string(),
            arch: env::consts::ARCH.to_string(),
        },
        root: root.to_string_lossy().into_owned(),
        home,
    };
    browser::configure(Path::new(&host.home));
    let variable = |name: &str| crate::connectors::variable(host.shell, name);
    let config = format!("{}/config.json", host.home);
    let services = Rc::new(RefCell::new(connector::load(
        host.files, &config, &variable,
    )?));
    let mut parts = parts(&services);
    if browser::enabled() {
        parts.tools.extend(browser::tools(None));
        browser::start();
    }
    let session = Session::open(parts, rails(host.files, &host.root), &host)?;
    let mut app = App::new(ui, &screen, &host, (session, services), interactive);
    app.welcome(&host.root)?;
    app.repl()
}

fn entry(name: &str, description: &str) -> MenuEntry {
    MenuEntry {
        name: name.to_string(),
        description: description.to_string(),
    }
}

impl<'a, W: Write + Send> App<'a, W> {
    pub fn new(
        ui: Ui<W>,
        screen: &'a Screen<W>,
        host: &'a Host<'a>,
        (session, services): (Session<'a>, connector::Shared),
        interactive: bool,
    ) -> Self {
        let app = App {
            ui,
            screen,
            host,
            session,
            services,
            interactive,
            queue: VecDeque::new(),
        };
        app.menus(&[]);
        let modes = app.session.modes();
        let footers = modes.iter().map(|(_, footer)| (*footer).to_string());
        lock(&app.ui).set_modes(footers.collect());
        app
    }

    pub fn menus(&self, models: &[String]) {
        let skills = self.session.skills();
        let commands = commands::COMMANDS.iter().chain(skills.iter());
        let plain = |names: &[&str]| names.iter().map(|name| entry(name, "")).collect();
        let listed = |entries: Vec<MenuEntry>, name: &str| (name.to_string(), entries);
        let providers = self.session.providers();
        let sessions = self.session.sessions();
        let mut term = lock(&self.ui);
        term.set_menu(commands.map(|(name, about)| entry(name, about)).collect());
        term.set_arguments(vec![
            listed(
                models.iter().map(|model| entry(model, "")).collect(),
                "model",
            ),
            listed(plain(&commands::EFFORTS), "effort"),
            listed(plain(&commands::CONNECTOR_ACTIONS), "connector"),
            listed(
                providers
                    .iter()
                    .map(|each| entry(each.info.id, each.info.label))
                    .collect(),
                "login",
            ),
            listed(
                providers
                    .iter()
                    .filter(|each| each.connected)
                    .map(|each| entry(each.info.id, each.info.label))
                    .collect(),
                "logout",
            ),
            listed(
                sessions
                    .iter()
                    .map(|each| entry(&each.id, &each.title))
                    .collect(),
                "resume",
            ),
        ]);
    }

    pub fn welcome(&self, root: &str) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let lines = [
            format!("{} {}", theme.accent(STAR), theme.bold(sys::brand::name())),
            theme.dim(&format!("  {root}")),
        ];
        term.print(&lines.join("\n"))
    }

    pub fn repl(&mut self) -> Result<(), String> {
        loop {
            let Some(text) = self.next_input()? else {
                return Ok(());
            };
            let input = text.trim();
            if input == "/exit" {
                return Ok(());
            }
            if let Err(message) = commands::handle(self, input) {
                lock(&self.ui).print(&format!("error: {message}"))?;
            }
        }
    }

    fn next_input(&mut self) -> Result<Option<String>, String> {
        let Some(queued) = self.queue.pop_front() else {
            return self.read();
        };
        let mut term = lock(&self.ui);
        term.set_queued(self.queue.iter().cloned().collect())?;
        if !commands::quiet(&queued) {
            term.print(&format!("> {queued}"))?;
        }
        Ok(Some(queued))
    }

    fn read(&mut self) -> Result<Option<String>, String> {
        if !self.interactive {
            return lock(&self.ui).read_line();
        }
        self.list_files()?;
        lock(&self.ui).prompt(&self.hint())?;
        loop {
            let event = lock(&self.ui).poll_event()?;
            match event {
                Event::Line(text) => {
                    if !commands::quiet(&text) {
                        lock(&self.ui).echo(&text)?;
                    }
                    return Ok(Some(text));
                }
                Event::Rewind => self.rewind()?,
                Event::Eof | Event::Interrupt => return Ok(None),
                Event::CycleMode(mode) => self.session.mode().store(mode, Ordering::SeqCst),
                Event::Unqueue | Event::Tick => thread::sleep(POLL),
            }
        }
    }

    fn list_files(&self) -> Result<(), String> {
        match builtin::tools::workspace_files(self.host.files, &self.host.root) {
            Ok(files) => {
                lock(&self.ui).set_files(files);
                Ok(())
            }
            Err(problem) => self
                .screen
                .notice(&format!("@ cannot suggest files: {problem}")),
        }
    }

    pub fn shell(&mut self, command: &str) -> Result<(), String> {
        let output = self.session.shell(command)?;
        let theme = *lock(&self.ui).theme();
        let shown = if output.is_empty() {
            "(no output)"
        } else {
            &output
        };
        lock(&self.ui).print(&format!(
            "{} {}\n{}",
            theme.bold("!"),
            command.trim(),
            theme.dim(shown)
        ))
    }

    pub fn hint(&self) -> String {
        format!(
            "{} · {}% context",
            self.session.model(),
            self.context_percent()
        )
    }

    pub fn context_percent(&self) -> u64 {
        let window = self.session.window().max(1);
        (self.session.used() * 100 / window).min(100)
    }

    pub fn turn(&mut self, text: &str, extra: Option<&str>) -> Result<(), String> {
        self.run(|session| session.send(text, extra))
    }

    pub fn compact(&mut self, focus: &str) -> Result<(), String> {
        let mut compacted = false;
        self.run(|session| {
            compacted = session.compact(focus)?;
            Ok(Outcome::default())
        })?;
        let said = if compacted {
            COMPACTED
        } else {
            NOTHING_TO_COMPACT
        };
        self.screen.notice(said)
    }

    pub fn waiting(&mut self, work: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        let mut result = Ok(());
        self.run(|_| {
            result = work();
            Ok(Outcome::default())
        })?;
        result
    }

    pub fn aside(&mut self, question: &str) -> Result<(), String> {
        self.run(|session| session.aside(question))
    }

    fn rewind(&mut self) -> Result<(), String> {
        match self.session.rewind()? {
            Some(text) => {
                lock(&self.ui).set_line(&text);
                self.screen.notice(REWOUND)
            }
            None => self.screen.notice(NO_REWIND),
        }
    }

    fn run(
        &mut self,
        work: impl FnOnce(&mut Session<'a>) -> Result<Outcome, Refusal>,
    ) -> Result<(), String> {
        lock(&self.ui).begin_turn()?;
        self.screen.cancel(false);
        let done = AtomicBool::new(false);
        let mode = self.session.mode();
        let (ui, screen, queue) = (&self.ui, self.screen, &mut self.queue);
        let session = &mut self.session;
        let (result, pumped) = if self.interactive {
            thread::scope(|scope| {
                let pumping = scope.spawn(|| pump(ui, queue, screen, &mode, &done));
                let result = work(session);
                done.store(true, Ordering::SeqCst);
                (result, pumping.join().unwrap_or(Ok(())))
            })
        } else {
            (work(session), Ok(()))
        };
        {
            let mut term = lock(&self.ui);
            term.end_stream()?;
            term.end_turn()?;
        }
        pumped?;
        match result {
            Ok(outcome) if outcome.cancelled => lock(&self.ui).print(INTERRUPTED),
            Ok(_) => Ok(()),
            Err(refusal) => Err(advice(&refusal)),
        }
    }
}

fn advice(refusal: &Refusal) -> String {
    let next = match refusal.kind {
        Kind::Unauthorized => " Connect again with /login.",
        Kind::TooLong => " Free room with /compact, or start over with /clear.",
        Kind::Overloaded => " The model is busy; try again in a moment.",
        Kind::Network => " Check the connection and send the message again.",
        Kind::Provider => "",
    };
    format!("{refusal}.{next}")
}

fn pump<W: Write>(
    ui: &Ui<W>,
    queue: &mut VecDeque<String>,
    screen: &Screen<W>,
    mode: &AtomicUsize,
    done: &AtomicBool,
) -> Result<(), String> {
    while !done.load(Ordering::SeqCst) {
        let event = lock(ui).poll_event();
        let event = event.inspect_err(|_| screen.cancel(true))?;
        match event {
            Event::Line(text) => {
                queue.push_back(text);
                lock(ui).set_queued(queue.iter().cloned().collect())?;
            }
            Event::Unqueue => {
                queue.pop_back();
            }
            Event::Interrupt => screen.cancel(true),
            Event::CycleMode(chosen) => mode.store(chosen, Ordering::SeqCst),
            Event::Eof | Event::Rewind | Event::Tick => thread::sleep(POLL),
        }
    }
    Ok(())
}
