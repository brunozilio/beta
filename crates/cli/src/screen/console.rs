use super::{Screen, Signing, Ui, lock, panel, signing};
use commands::{Console, Entry, Seen, Tab, Tone};
use harness::Usage;
use sdk::ports::Callback;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;
use ui::editor::MenuEntry;
use ui::gauge::{self, Gauge, Slice};
use ui::slider::Slider;
use ui::terminal::{Event, Watched};
use ui::theme::Theme;

pub const POLL: Duration = Duration::from_millis(8);

fn entries(entries: Vec<Entry>) -> Vec<MenuEntry> {
    let entry = |each: Entry| MenuEntry {
        name: each.name,
        description: each.description,
    };
    entries.into_iter().map(entry).collect()
}

impl<W: Write + Send> Console for Screen<W> {
    fn signing(
        &self,
        title: &str,
        callback: &dyn Callback,
        work: &mut (dyn FnMut() + Send),
    ) -> Result<bool, String> {
        let interactive = lock(&self.ui).interactive();
        let on = Signing {
            ui: &self.ui,
            screen: self,
            callback,
            interactive,
        };
        let done = signing(&on, title, || {
            work();
            Ok(())
        })?;
        Ok(done.is_some())
    }

    fn notice(&self, text: &str) -> Result<(), String> {
        Screen::notice(self, text)
    }

    fn notice_for_now(&self, text: &str) -> Result<(), String> {
        Screen::notice_for_now(self, text)
    }

    fn brief(&self, text: &str) -> Result<(), String> {
        Screen::brief(self, text)
    }

    fn withdraw(&self) -> Result<(), String> {
        Screen::withdraw(self)
    }

    fn print(&self, text: &str) -> Result<(), String> {
        lock(&self.ui).print(text)
    }

    fn clear(&self) -> Result<(), String> {
        lock(&self.ui).clear()
    }

    fn tone(&self, tone: Tone, text: &str) -> String {
        let theme = *lock(&self.ui).theme();
        match tone {
            Tone::Dim => theme.dim(text),
            Tone::Bold => theme.bold(text),
        }
    }

    fn choose(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        lock(&self.ui).choose(title, body, choices)
    }

    fn pick(&self, title: &str, choices: &[&str]) -> Result<Option<usize>, String> {
        lock(&self.ui).pick(title, choices, Vec::new())
    }

    fn watch(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        let watched = lock(&self.ui).watch(title, body, choices, changed)?;
        Ok(match watched {
            Watched::Picked(at) => Seen::Picked(at),
            Watched::Closed => Seen::Closed,
            Watched::Changed => Seen::Changed,
        })
    }

    fn text(&self, title: &str) -> Result<Option<String>, String> {
        lock(&self.ui).text(title)
    }

    fn secret(&self, title: &str) -> Result<Option<String>, String> {
        lock(&self.ui).secret(title)
    }

    fn tabs(&self, tabs: Vec<Tab>) -> Result<bool, String> {
        lock(&self.ui).panel(tabs)
    }

    fn slide(
        &self,
        title: &str,
        levels: &[&str],
        selected: usize,
    ) -> Result<Option<usize>, String> {
        lock(&self.ui).slide(Slider::new(title, levels, selected))
    }

    fn fields(
        &self,
        title: &str,
        fields: &[(&str, String)],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        let mut term = lock(&self.ui);
        let lines = panel::body(fields, term.columns());
        if !term.interactive() {
            drop(term);
            Screen::notice(self, &format!("{title}{}", lines.join("\n")))?;
            return Ok(None);
        }
        let rows: Vec<&str> = lines.iter().map(String::as_str).collect();
        term.choose(title, &rows, choices)
    }

    fn gauge(&self, model: &str, usage: &Usage) -> Vec<String> {
        let slice = |label, tokens, paint| Slice {
            label,
            tokens,
            paint,
        };
        let slices = [
            slice("System prompt", usage.system, Theme::dim),
            slice("System tools", usage.tools, Theme::cyan),
            slice("Agents", usage.agents, Theme::blue_bright),
            slice("Skills", usage.skills, Theme::accent),
            slice("Messages", usage.messages, Theme::green),
        ];
        let gauge = Gauge {
            model,
            slices: &slices,
            buffer: usage.buffer,
            window: usage.window,
        };
        let theme = *lock(&self.ui).theme();
        gauge::render(&theme, &gauge)
    }

    fn menu(&self, menu: Vec<Entry>, arguments: Vec<(String, Vec<Entry>)>) {
        let arguments = arguments
            .into_iter()
            .map(|(name, each)| (name, entries(each)))
            .collect();
        let mut term = lock(&self.ui);
        term.set_menu(entries(menu));
        term.set_arguments(arguments);
    }

    fn working(
        &self,
        queue: &mut VecDeque<String>,
        mode: &AtomicUsize,
        work: &mut dyn FnMut(),
    ) -> Result<(), String> {
        let interactive = {
            let mut term = lock(&self.ui);
            term.begin_turn()?;
            term.interactive()
        };
        self.cancel(false);
        let done = AtomicBool::new(false);
        let pumped = if interactive {
            thread::scope(|scope| {
                let pumping = scope.spawn(|| pump(&self.ui, queue, self, mode, &done));
                work();
                done.store(true, Ordering::SeqCst);
                pumping.join().unwrap_or(Ok(()))
            })
        } else {
            work();
            Ok(())
        };
        {
            let mut term = lock(&self.ui);
            term.end_stream()?;
            term.end_turn()?;
        }
        pumped
    }

    fn suggest(&self, next: &str) -> Result<(), String> {
        lock(&self.ui).suggest(next)
    }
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
