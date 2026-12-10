use super::{Screen, Signing, lock, panel, signing, zone};
use commands::{Console, Entry, Meter, Picture, Seen, Tab, Tone, Zone};
use sdk::ports::Callback;
use std::io::Write;

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use ui::editor::MenuEntry;
use ui::gauge::{self, Gauge, Paint, Slice};
use ui::slider::Slider;
use ui::terminal::Watched;
use ui::theme::Theme;

pub const POLL: Duration = Duration::from_millis(8);
const CODE_TITLE: &str = "Remote control";

const PAINTS: [Paint; 5] = [
    Theme::dim,
    Theme::cyan,
    Theme::blue_bright,
    Theme::accent,
    Theme::green,
];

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
        self.phone_note("", text);
        Screen::notice(self, text)
    }

    fn notice_for_now(&self, text: &str) -> Result<(), String> {
        self.phone_note("", text);
        Screen::notice_for_now(self, text)
    }

    fn brief(&self, text: &str) -> Result<(), String> {
        self.phone_note(text, "");
        Screen::brief(self, text)
    }

    fn withdraw(&self) -> Result<(), String> {
        Screen::withdraw(self)
    }

    fn print(&self, text: &str) -> Result<(), String> {
        self.phone_note("", text);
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
            Tone::Accent => theme.accent(text),
        }
    }

    fn choose(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        let lines: Vec<String> = body.iter().map(|line| (*line).to_string()).collect();
        if let Some(picked) = self.phone_choice(title, &lines, choices) {
            return Ok(picked);
        }
        lock(&self.ui).choose(title, body, choices)
    }

    fn pick(&self, title: &str, choices: &[&str]) -> Result<Option<usize>, String> {
        if let Some(picked) = self.phone_choice(title, &[], choices) {
            return Ok(picked);
        }
        lock(&self.ui).pick(title, choices, Vec::new())
    }

    fn watch(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        let lines: Vec<String> = body.iter().map(|line| (*line).to_string()).collect();
        if let Some(picked) = self.phone_choice(title, &lines, choices) {
            return Ok(picked.map_or(Seen::Closed, Seen::Picked));
        }
        let watched = lock(&self.ui).watch(title, body, choices, changed)?;
        Ok(match watched {
            Watched::Picked(at) => Seen::Picked(at),
            Watched::Closed => Seen::Closed,
            Watched::Changed => Seen::Changed,
        })
    }

    fn text(&self, title: &str) -> Result<Option<String>, String> {
        if let Some(typed) = self.phone_text(title) {
            return Ok(typed);
        }
        lock(&self.ui).text(title)
    }

    fn secret(&self, title: &str) -> Result<Option<String>, String> {
        lock(&self.ui).secret(title)
    }

    fn tabs(&self, tabs: Vec<Tab>, opened: usize) -> Result<bool, String> {
        let sections = tabs
            .iter()
            .map(|(title, lines)| format!("{title}\n{}", lines.join("\n")));
        if self.phone_note("", &sections.collect::<Vec<_>>().join("\n\n")) {
            return Ok(true);
        }
        lock(&self.ui).panel(tabs, opened)
    }

    fn slide(
        &self,
        title: &str,
        levels: &[&str],
        selected: usize,
    ) -> Result<Option<usize>, String> {
        let now = levels.get(selected).map(|level| format!("Now: {level}"));
        if let Some(picked) = self.phone_choice(title, &Vec::from_iter(now), levels) {
            return Ok(picked);
        }
        lock(&self.ui).slide(Slider::new(title, levels, selected))
    }

    fn fields(
        &self,
        title: &str,
        fields: &[(&str, String)],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        let shown: Vec<String> = fields
            .iter()
            .map(|(label, value)| format!("{label}: {value}"))
            .collect();
        if let Some(picked) = self.phone_choice(title, &shown, choices) {
            return Ok(picked);
        }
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

    fn gauge(&self, meter: &Meter) -> Vec<String> {
        let slices: Vec<Slice> = meter
            .slices
            .iter()
            .enumerate()
            .map(|(at, (label, tokens))| Slice {
                label,
                tokens: *tokens,
                paint: PAINTS[at % PAINTS.len()],
            })
            .collect();
        let gauge = Gauge {
            model: &meter.title,
            slices: &slices,
            buffer: meter.buffer,
            window: meter.window,
        };
        let theme = *lock(&self.ui).theme();
        gauge::render(&theme, &gauge)
    }

    fn zone(&self) -> Zone {
        zone::local()
    }

    fn pictures(&self) -> Vec<Picture> {
        let taken = lock(&self.ui).take_images();
        let picture = |image: ui::attach::Image| Picture {
            media_type: image.media_type.to_string(),
            bytes: image.bytes,
        };
        taken.into_iter().map(picture).collect()
    }

    fn menu(&self, menu: Vec<Entry>, arguments: Vec<(String, Vec<Entry>)>) {
        let pair = |each: &Entry| (each.name.clone(), each.description.clone());
        let commands: Vec<(String, String)> = menu.iter().map(pair).collect();
        let options: Vec<(String, Vec<(String, String)>)> = arguments
            .iter()
            .map(|(name, each)| (name.clone(), each.iter().map(pair).collect()))
            .collect();
        self.remote.menu(&commands, &options);
        let arguments = arguments
            .into_iter()
            .map(|(name, each)| (name, entries(each)))
            .collect();
        let mut term = lock(&self.ui);
        term.set_menu(entries(menu));
        term.set_arguments(arguments);
    }

    fn working(&self, work: &mut dyn FnMut()) -> Result<(), String> {
        let interactive = {
            let mut term = lock(&self.ui);
            term.begin_turn()?;
            term.interactive()
        };
        self.cancel(false);
        let done = AtomicBool::new(false);
        let pumped = if interactive {
            thread::scope(|scope| {
                let pumping = scope.spawn(|| self.pump(&done));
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

    fn code(
        &self,
        code: &str,
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        let lines = ui::qr::lines(code)?;
        let body: Vec<&str> = lines.iter().map(String::as_str).collect();
        self.watch(CODE_TITLE, &body, choices, changed)
    }
}
