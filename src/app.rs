use std::collections::VecDeque;
use std::env;
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, ScopedJoinHandle};
use std::time::Duration;

use ui::terminal::{Event, Terminal};
use ui::theme::{self, BULLET, STAR, Theme};

use crate::commands;
use crate::data;
use crate::play::{Player, Stop};
use crate::script::Step;

const POLL: Duration = Duration::from_millis(8);
const PACE: Duration = Duration::from_millis(22);
const INTERRUPTED: &str = "Interrupted · What should the agent do instead?";
const CRASHED: &str = "the turn crashed. Restart and try again.";
const NO_REWIND: &str = "Nothing to rewind: this build runs on mock data.";
const BTW: &str = "/btw ";

pub type Ui<W> = Arc<Mutex<Terminal<W>>>;

pub fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Session<W: Write> {
    pub ui: Ui<W>,
    pub interactive: bool,
    pub pace: Duration,
    pub model: String,
    pub effort: String,
    pub used: u64,
    pub queue: VecDeque<String>,
    pub next: usize,
    pub allowed: Mutex<Vec<String>>,
}

pub fn run() -> Result<(), String> {
    sys::brand::detect();
    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let ui = Arc::new(Mutex::new(Terminal::open(data::menu())));
    let mut session = Session::new(ui, interactive, PACE);
    session.welcome()?;
    session.repl()
}

impl<W: Write + Send> Session<W> {
    pub fn new(ui: Ui<W>, interactive: bool, pace: Duration) -> Session<W> {
        {
            let mut term = lock(&ui);
            term.set_arguments(data::arguments());
            term.set_files(data::files());
        }
        Session {
            ui,
            interactive,
            pace,
            model: data::MODELS[0].to_string(),
            effort: data::DEFAULT_EFFORT.to_string(),
            used: data::STARTING_CONTEXT,
            queue: VecDeque::new(),
            next: 0,
            allowed: Mutex::new(Vec::new()),
        }
    }

    pub fn welcome(&self) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let lines = [
            format!("{} {}", theme.accent(STAR), theme.bold(sys::brand::shown())),
            theme.dim(&format!("  {} · {}", place(), data::SESSION_ID)),
            theme.dim("  mock data · /demo plays a scenario · /help lists the commands"),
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
        term.print(&format!("> {queued}"))?;
        Ok(Some(queued))
    }

    fn read(&self) -> Result<Option<String>, String> {
        if !self.interactive {
            return lock(&self.ui).read_line();
        }
        lock(&self.ui).prompt(&self.hint())?;
        loop {
            let event = lock(&self.ui).poll_event()?;
            match event {
                Event::Line(text) => {
                    lock(&self.ui).echo(&text)?;
                    return Ok(Some(text));
                }
                Event::Rewind => self.notice(NO_REWIND)?,
                Event::Eof | Event::Interrupt => return Ok(None),
                Event::CycleMode(_) | Event::Unqueue | Event::Tick => thread::sleep(POLL),
            }
        }
    }

    pub fn hint(&self) -> String {
        format!("{} · {}% context", self.model, self.context_percent())
    }

    pub fn context_percent(&self) -> u64 {
        ((self.used as f64 / data::WINDOW as f64) * 100.0).round() as u64
    }

    pub fn notice(&self, text: &str) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let single = !text.contains('\n') && !text.contains('\x1b');
        let lines: Vec<String> = match single {
            true => vec![theme.dim(text)],
            false => text.split('\n').map(str::to_string).collect(),
        };
        term.attach(&theme::branch(&theme, &lines))
    }

    pub fn turn(&mut self, steps: &[Step]) -> Result<Stop, String> {
        lock(&self.ui).begin_turn()?;
        let cancel = AtomicBool::new(false);
        let spent = AtomicU64::new(0);
        let player = Player {
            ui: &self.ui,
            cancel: &cancel,
            allowed: &self.allowed,
            spent: &spent,
            pace: self.pace,
        };
        let stop = match self.interactive {
            true => pumped(&self.ui, &mut self.queue, &cancel, || player.play(steps)),
            false => player.play(steps),
        };
        lock(&self.ui).end_turn()?;
        self.used = (self.used + data::TURN_INPUT + spent.load(Ordering::SeqCst)).min(data::WINDOW);
        if stop == Ok(Stop::Cancelled) {
            lock(&self.ui).print(INTERRUPTED)?;
        }
        stop
    }
}

fn pumped<W: Write + Send>(
    ui: &Ui<W>,
    queue: &mut VecDeque<String>,
    cancel: &AtomicBool,
    work: impl FnOnce() -> Result<Stop, String> + Send,
) -> Result<Stop, String> {
    thread::scope(|scope| {
        let worker = scope.spawn(work);
        let pumping = pump(ui, queue, cancel, &worker);
        if pumping.is_err() {
            cancel.store(true, Ordering::SeqCst);
        }
        let stop = worker.join().unwrap_or_else(|_| Err(CRASHED.to_string()));
        pumping.and(stop)
    })
}

fn pump<W: Write>(
    ui: &Ui<W>,
    queue: &mut VecDeque<String>,
    cancel: &AtomicBool,
    worker: &ScopedJoinHandle<'_, Result<Stop, String>>,
) -> Result<(), String> {
    while !worker.is_finished() {
        let event = lock(ui).poll_event()?;
        match event {
            Event::Line(text) => match text.strip_prefix(BTW) {
                Some(question) => aside(ui, question.trim())?,
                None => {
                    queue.push_back(text);
                    lock(ui).set_queued(queue.iter().cloned().collect())?;
                }
            },
            Event::Unqueue => {
                queue.pop_back();
            }
            Event::Interrupt => cancel.store(true, Ordering::SeqCst),
            Event::CycleMode(_) | Event::Eof | Event::Rewind | Event::Tick => thread::sleep(POLL),
        }
    }
    Ok(())
}

fn aside<W: Write>(ui: &Ui<W>, question: &str) -> Result<(), String> {
    let mut term = lock(ui);
    let theme = *term.theme();
    term.print(&aside_text(&theme, question, data::ASIDE))
}

fn aside_text(theme: &Theme, question: &str, answer: &str) -> String {
    let heading = format!("{BULLET} {}", theme.dim(&format!("/btw {question}")));
    let lines: Vec<String> = answer.split('\n').map(str::to_string).collect();
    format!("{heading}\n{}", theme::branch(theme, &lines))
}

fn place() -> String {
    let cwd = env::current_dir()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    match env::var("HOME") {
        Ok(home) if !home.is_empty() && cwd.starts_with(&home) => {
            format!("~{}", &cwd[home.len()..])
        }
        _ => cwd,
    }
}

#[cfg(test)]
mod tests {
    use super::aside_text;
    use crate::sink;
    use ui::theme::{Level, Theme, strip};

    #[test]
    fn the_hint_names_the_model_and_how_full_the_context_is() {
        let (mut session, _) = sink::session();
        session.used = 50_000;
        assert_eq!(session.hint(), "claude/claude-opus-5-5 · 25% context");
    }

    #[test]
    fn the_welcome_says_the_data_is_mock() {
        let (session, sink) = sink::session();
        session.welcome().unwrap();
        let shown = strip(&sink.text());
        assert!(shown.contains("✻ super"));
        assert!(shown.contains("mock data"));
    }

    #[test]
    fn an_aside_repeats_the_question_above_its_answer() {
        let theme = Theme::new(Level::Plain);
        assert_eq!(
            aside_text(&theme, "why?", "because"),
            "⏺ /btw why?\n  ⎿  because"
        );
    }
}
