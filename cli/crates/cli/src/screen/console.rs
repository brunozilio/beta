use super::ops::Op;
use super::{GRACE, Screen, Signing, lock, panel, signing, zone};
use commands::{Aside, Console, Entry, Filled, Meter, Picture, Seen, Step, Tab, Tone, Zone};
use sdk::ports::Callback;
use std::io::Write;

use std::time::Duration;
use ui::editor::MenuEntry;
use ui::gauge::{self, Gauge, Paint, Slice};
use ui::slider::Slider;
use ui::terminal::Watched;
use ui::theme::Theme;
use words::tr;

pub const POLL: Duration = Duration::from_millis(4);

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

pub fn gauged(theme: &Theme, meter: &Meter) -> Vec<String> {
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
    gauge::render(theme, &gauge)
}

impl<W: Write + Send + 'static> Console for Screen<W> {
    fn signing(
        &self,
        title: &str,
        callback: &dyn Callback,
        work: &mut (dyn FnMut() + Send),
    ) -> Result<bool, String> {
        let ui = self.private();
        let interactive = lock(&ui).interactive();
        let on = Signing {
            ui: &ui,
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

    fn brief(&self, text: &str) -> Result<(), String> {
        Screen::brief(self, text)
    }

    fn withdraw(&self) -> Result<(), String> {
        Screen::withdraw(self)
    }

    fn print(&self, text: &str) -> Result<(), String> {
        Screen::print(self, text)
    }

    fn moved(&self, mode: usize) -> Result<(), String> {
        Screen::moved(self, mode)
    }

    fn clear(&self) -> Result<(), String> {
        self.play(Op::Clear)
    }

    fn replay(&self, messages: &[sdk::Message], tallies: &[(usize, String)]) -> Result<(), String> {
        Screen::replay(self, messages, tallies)
    }

    fn tone(&self, tone: Tone, text: &str) -> String {
        let theme = *lock(&self.commanding()).theme();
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
        lock(&self.asking(title)).choose(title, body, choices)
    }

    fn pick(&self, title: &str, choices: &[&str]) -> Result<Option<usize>, String> {
        lock(&self.asking(title)).pick(title, choices, Vec::new())
    }

    fn turn(
        &self,
        title: &str,
        choices: &[&str],
        turns: &[bool],
    ) -> Result<Option<(usize, isize)>, String> {
        lock(&self.asking(title)).turn(title, choices, turns)
    }

    fn watch(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        seen(lock(&self.asking(title)).watch(title, body, choices, changed)?)
    }

    fn offer(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        let view = self.asking(title);
        let choices = (choices, GRACE);
        seen(lock(&view).propose(title, body, choices, changed)?)
    }

    fn text(&self, title: &str) -> Result<Option<String>, String> {
        lock(&self.asking(title)).text(title)
    }

    fn secret(&self, title: &str) -> Result<Option<String>, String> {
        self.dialogued(title);
        lock(&self.private()).secret(title)
    }

    fn form(&self, steps: &[Step], submit: &str, back: bool) -> Result<Filled, String> {
        self.filled(steps, submit, back)
    }

    fn loading(&self, title: &str, text: &str, work: &mut dyn FnMut()) -> Result<(), String> {
        self.loaded_while(title, text, work)
    }

    fn tabs(&self, tabs: Vec<Tab>, opened: usize) -> Result<bool, String> {
        lock(&self.commanding()).panel(tabs, opened)
    }

    fn slide(
        &self,
        title: &str,
        levels: &[&str],
        selected: usize,
    ) -> Result<Option<usize>, String> {
        lock(&self.asking(title)).slide(Slider::new(title, levels, selected))
    }

    fn fields(
        &self,
        title: &str,
        fields: &[(&str, String)],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        let view = self.asking(title);
        let mut term = lock(&view);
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
        let theme = *lock(&self.commanding()).theme();
        gauged(&theme, meter)
    }

    fn zone(&self) -> Zone {
        zone::local()
    }

    fn pictures(&self) -> Vec<Picture> {
        let taken = lock(&self.commanding()).take_images();
        let picture = |image: ui::attach::Image| Picture {
            media_type: image.media_type.to_string(),
            bytes: image.bytes,
        };
        taken.into_iter().map(picture).collect()
    }

    fn menu(&self, menu: Vec<Entry>, arguments: Vec<(String, Vec<Entry>)>) {
        let arguments = arguments
            .into_iter()
            .map(|(name, each)| (name, entries(each)))
            .collect();
        let _ = self.menus(entries(menu), arguments);
    }

    fn mentions(&self, agents: Vec<Entry>, skills: Vec<Entry>) {
        let _ = self.mentioned(entries(agents), entries(skills));
    }

    fn working(&self, work: &mut dyn FnMut()) -> Result<(), String> {
        self.turning(work, None)
    }

    fn working_beside(&self, work: &mut dyn FnMut(), aside: &Aside) -> Result<(), String> {
        self.turning(work, Some(aside))
    }

    fn quietly(&self, work: &mut dyn FnMut()) -> Result<(), String> {
        self.pumped(work, None)
    }

    fn edit(&self, path: &str) -> Result<String, String> {
        self.edit_file(path)
    }

    fn copy(&self, text: &str) -> Result<(), String> {
        lock(&self.commanding()).copy(text);
        Ok(())
    }

    fn note(&self, did: &str, fields: &[(&str, &str)]) {
        Screen::note(self, did, fields);
    }

    fn reveal(&self, folder: &str) -> Result<(), String> {
        self.open_folder(folder)
    }

    fn suggest(&self, next: &str) -> Result<(), String> {
        self.suggested(next)
    }

    fn code(
        &self,
        code: &str,
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        let lines = ui::qr::lines(code)?;
        let body: Vec<&str> = lines.iter().map(String::as_str).collect();
        self.watch(tr!("Remote control"), &body, choices, changed)
    }
}

impl<W: Write + Send + 'static> Screen<W> {
    fn turning(&self, work: &mut dyn FnMut(), aside: Option<&Aside>) -> Result<(), String> {
        self.play(Op::BeginTurn)?;
        let pumped = self.pumped(work, aside);
        self.play(Op::EndTurn)?;
        pumped
    }
}

fn seen(watched: Watched) -> Result<Seen, String> {
    Ok(match watched {
        Watched::Picked(at) => Seen::Picked(at),
        Watched::Closed => Seen::Closed,
        Watched::Changed => Seen::Changed,
    })
}

#[cfg(test)]
mod tests;
