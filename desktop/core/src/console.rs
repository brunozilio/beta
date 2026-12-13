//! The `Console` of the slash commands: every menu, picker and form of the
//! terminal becomes a question in the window.

use crate::front::{DesktopFront, Pending, Update};
use crate::shown::{Asked, Shown};
use commands::{Aside, Console, Entry, Filled, Meter, Picture, Seen, Step, Tab, Tone, Zone};
use sdk::ports::Callback;

fn question(title: &str, body: &[&str], choices: &[&str]) -> Asked {
    let text = std::iter::once(title)
        .chain(body.iter().copied())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    Asked {
        header: title.chars().take(12).collect(),
        text,
        choices: choices
            .iter()
            .map(|choice| ((*choice).to_string(), String::new()))
            .collect(),
        multi: false,
        secret: false,
    }
}

fn first(answers: Option<Vec<Vec<String>>>) -> Option<String> {
    answers?.into_iter().next()?.into_iter().next()
}

/// The place of the picked label among the choices; a typed answer has none.
pub fn picked(choices: &[&str], answer: Option<&str>) -> Option<usize> {
    choices.iter().position(|choice| Some(*choice) == answer)
}

impl DesktopFront {
    fn one(&self, title: &str, body: &[&str], choices: &[&str]) -> Option<String> {
        first(self.asked(vec![question(title, body, choices)]))
    }

    fn note(&self, text: &str) -> Result<(), String> {
        self.send(Update::Show(Shown::Note(text.to_string())));
        Ok(())
    }

    fn chosen(&self, title: &str, body: &[&str], choices: &[&str]) -> Option<usize> {
        picked(choices, self.one(title, body, choices).as_deref())
    }
}

impl Console for DesktopFront {
    fn signing(
        &self,
        title: &str,
        _callback: &dyn Callback,
        work: &mut (dyn FnMut() + Send),
    ) -> Result<bool, String> {
        self.note(title)?;
        work();
        Ok(true)
    }

    fn notice(&self, text: &str) -> Result<(), String> {
        self.note(text)
    }

    fn brief(&self, text: &str) -> Result<(), String> {
        self.note(text)
    }

    fn withdraw(&self) -> Result<(), String> {
        Ok(())
    }

    fn print(&self, text: &str) -> Result<(), String> {
        self.note(text)
    }

    fn clear(&self) -> Result<(), String> {
        self.send(Update::Clear);
        Ok(())
    }

    fn replay(
        &self,
        messages: &[sdk::Message],
        _tallies: &[(usize, String)],
    ) -> Result<(), String> {
        self.send(Update::Replay(crate::replay::items(messages, _tallies)));
        Ok(())
    }

    fn tone(&self, _tone: Tone, text: &str) -> String {
        text.to_string()
    }

    fn choose(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        Ok(self.chosen(title, body, choices))
    }

    fn pick(&self, title: &str, choices: &[&str]) -> Result<Option<usize>, String> {
        Ok(self.chosen(title, &[], choices))
    }

    fn turn(
        &self,
        title: &str,
        choices: &[&str],
        _turns: &[bool],
    ) -> Result<Option<(usize, isize)>, String> {
        Ok(self.chosen(title, &[], choices).map(|index| (index, 0)))
    }

    fn watch(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        _changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        Ok(self
            .chosen(title, body, choices)
            .map_or(Seen::Closed, Seen::Picked))
    }

    fn text(&self, title: &str) -> Result<Option<String>, String> {
        Ok(self.one(title, &[], &[]))
    }

    fn secret(&self, title: &str) -> Result<Option<String>, String> {
        let mut asked = question(title, &[], &[]);
        asked.secret = true;
        Ok(first(self.asked(vec![asked])))
    }

    fn form(&self, steps: &[Step], _submit: &str, _back: bool) -> Result<Filled, String> {
        let questions = steps.iter().map(|step| {
            let choices: Vec<&str> = step.choices.iter().map(String::as_str).collect();
            let mut asked = question(&step.title, &[], &choices);
            asked.header = step.header.clone();
            asked.secret = step.secret;
            asked
        });
        let Some(answers) = self.asked(questions.collect()) else {
            return Ok(Filled::Left);
        };
        Ok(Filled::Done(
            answers.into_iter().map(|each| each.join(", ")).collect(),
        ))
    }

    fn loading(&self, title: &str, _text: &str, work: &mut dyn FnMut()) -> Result<(), String> {
        self.send(Update::Show(Shown::Running(title.to_string())));
        work();
        Ok(())
    }

    fn tabs(&self, tabs: Vec<Tab>, opened: usize) -> Result<bool, String> {
        Ok(self.wait(
            |reply| Pending::Sheet {
                tabs,
                opened,
                reply,
            },
            false,
        ))
    }

    fn slide(
        &self,
        title: &str,
        levels: &[&str],
        _selected: usize,
    ) -> Result<Option<usize>, String> {
        Ok(self.chosen(title, &[], levels))
    }

    fn fields(
        &self,
        title: &str,
        fields: &[(&str, String)],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        let lines: Vec<String> = fields
            .iter()
            .map(|(name, value)| format!("{name}: {value}"))
            .collect();
        let body: Vec<&str> = lines.iter().map(String::as_str).collect();
        Ok(self.chosen(title, &body, choices))
    }

    fn gauge(&self, meter: &Meter) -> Vec<String> {
        let used: u64 = meter.slices.iter().map(|(_, tokens)| tokens).sum();
        let mut lines = vec![format!("{}: {used} / {}", meter.title, meter.window)];
        lines.extend(
            meter
                .slices
                .iter()
                .map(|(name, tokens)| format!("  {name}: {tokens}")),
        );
        lines
    }

    fn zone(&self) -> Zone {
        Zone::default()
    }

    fn pictures(&self) -> Vec<Picture> {
        self.pictures
            .lock()
            .map(|mut held| std::mem::take(&mut *held))
            .unwrap_or_default()
    }

    fn menu(&self, entries: Vec<Entry>, _arguments: Vec<(String, Vec<Entry>)>) {
        let named = entries
            .into_iter()
            .map(|each| (each.name, each.description));
        self.send(Update::Menu(named.collect()));
    }

    fn mentions(&self, _agents: Vec<Entry>, _skills: Vec<Entry>) {}

    fn working(&self, work: &mut dyn FnMut()) -> Result<(), String> {
        work();
        Ok(())
    }

    fn working_beside(&self, work: &mut dyn FnMut(), _aside: &Aside) -> Result<(), String> {
        work();
        Ok(())
    }

    fn suggest(&self, _next: &str) -> Result<(), String> {
        Ok(())
    }

    fn moved(&self, _mode: usize) -> Result<(), String> {
        Ok(())
    }

    fn code(
        &self,
        code: &str,
        choices: &[&str],
        _changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        Ok(self
            .chosen(code, &[], choices)
            .map_or(Seen::Closed, Seen::Picked))
    }
}

#[cfg(test)]
mod tests;
