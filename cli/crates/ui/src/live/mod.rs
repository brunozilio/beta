mod follow;

pub use follow::Fed;

use std::time::Instant;

use super::theme::{self, Level, STAR, Theme};
use words::tr;

const SHOWN_STEPS: usize = 3;
const SHOWN_RUNS: usize = 4;
const KEPT_ENTRIES: usize = 400;
const KEPT_RUNS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Person(String),
    Step(String),
    Text(String),
    Result { ok: bool, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Done,
    Failed,
    Stopped,
}

impl End {
    pub fn word(self) -> &'static str {
        match self {
            End::Done => words::tr!("Done"),
            End::Failed => words::tr!("Failed"),
            End::Stopped => words::tr!("Stopped"),
        }
    }
}

pub struct Run {
    pub serial: usize,
    pub detached: bool,
    pub id: String,
    pub agent: String,
    pub label: String,
    pub prompt: String,
    pub entries: Vec<Entry>,
    pub ended: Option<(End, u64)>,
    count: usize,
    tokens: u64,
    started: Instant,
}

impl Run {
    fn new(serial: usize, id: &str, agent: &str, label: &str, prompt: &str) -> Run {
        Run {
            serial,
            detached: false,
            id: id.to_string(),
            agent: agent.to_string(),
            label: label.to_string(),
            prompt: prompt.to_string(),
            entries: Vec::new(),
            ended: None,
            count: 0,
            tokens: 0,
            started: Instant::now(),
        }
    }

    pub fn running(&self) -> bool {
        self.ended.is_none()
    }

    pub fn tokens(&self) -> u64 {
        self.tokens
    }

    pub fn seconds(&self) -> u64 {
        self.ended
            .map_or_else(|| self.started.elapsed().as_secs(), |(_, at)| at)
    }

    pub fn stats(&self) -> String {
        words::tr!(
            "{} · {} tokens · {}s",
            theme::counted(
                self.count,
                words::tr!("1 tool use"),
                words::tr!("{} tool uses")
            ),
            theme::format_tokens(self.tokens),
            self.seconds()
        )
    }

    fn last_steps(&self) -> Vec<&str> {
        let steps = self.entries.iter().rev().filter_map(|entry| match entry {
            Entry::Step(step) => Some(step.as_str()),
            _ => None,
        });
        let mut last: Vec<&str> = steps.take(SHOWN_STEPS).collect();
        last.reverse();
        last
    }

    fn record(&mut self, entry: Entry) {
        self.entries.push(entry);
        if self.entries.len() > KEPT_ENTRIES {
            self.entries.remove(0);
        }
    }
}

#[derive(Default)]
pub struct Live {
    runs: Vec<Run>,
    made: usize,
}

impl Live {
    pub fn start(&mut self, id: &str, agent: &str, label: &str, prompt: &str) {
        self.made += 1;
        self.runs
            .push(Run::new(self.made, id, agent, label, prompt));
        if self.runs.len() > KEPT_RUNS
            && let Some(old) = self.runs.iter().position(|run| !run.running())
        {
            self.runs.remove(old);
        }
    }

    fn run(&mut self, id: &str) -> &mut Run {
        let found = self
            .runs
            .iter()
            .rposition(|run| run.running() && run.id == id);
        let at = match found {
            Some(at) => at,
            None => {
                self.start(id, "", id, "");
                self.runs.len() - 1
            }
        };
        &mut self.runs[at]
    }

    pub fn step(&mut self, id: &str, step: &str) {
        let run = self.run(id);
        run.count += 1;
        run.record(Entry::Step(step.to_string()));
    }

    pub fn said(&mut self, id: &str, text: &str) {
        let run = self.run(id);
        if let Some(Entry::Text(last)) = run.entries.last_mut() {
            last.push_str(text);
            return;
        }
        run.record(Entry::Text(text.to_string()));
    }

    pub fn result(&mut self, id: &str, ok: bool, text: &str) {
        let text = text.to_string();
        self.run(id).record(Entry::Result { ok, text });
    }

    pub fn told(&mut self, serial: usize, text: &str) {
        if let Some(run) = self.runs.iter_mut().find(|run| run.serial == serial) {
            run.record(Entry::Person(text.to_string()));
        }
    }

    pub fn tokens(&mut self, id: &str, count: u64) {
        let run = self.run(id);
        run.tokens = run.tokens.saturating_add(count);
    }

    pub fn finish(&mut self, id: &str, end: End) -> Option<String> {
        let running = |run: &Run| run.running();
        let at = self
            .runs
            .iter()
            .rposition(|run| running(run) && run.id == id)
            .or_else(|| self.runs.iter().position(running))?;
        let run = &mut self.runs[at];
        run.ended = Some((end, run.started.elapsed().as_secs()));
        Some(format!("{} ({})", end.word(), run.stats()))
    }

    pub fn settle(&mut self) {
        for run in self.runs.iter_mut().filter(|run| run.running()) {
            run.ended = Some((End::Stopped, run.started.elapsed().as_secs()));
        }
    }

    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    pub fn running(&self) -> usize {
        self.runs.iter().filter(|run| run.running()).count()
    }

    pub fn find(&self, serial: usize) -> Option<&Run> {
        self.runs.iter().find(|run| run.serial == serial)
    }

    pub fn height(&self, columns: usize) -> usize {
        self.lines(&Theme::new(Level::Plain), columns).len()
    }

    pub fn lines(&self, theme: &Theme, columns: usize) -> Vec<String> {
        let room = step_room(columns);
        let active: Vec<&Run> = self.active().collect();
        let alone = active.len() == 1;
        let mut out = Vec::new();
        for run in active.iter().take(SHOWN_RUNS) {
            let stats = theme.dim(&format!("· {}", run.stats()));
            let head = format!("{} {} {stats}", theme.accent(STAR), theme.bold(&run.label));
            out.push(theme::fit(&head, columns));
            let steps = if alone { run.last_steps() } else { Vec::new() };
            for step in &steps {
                out.extend(step_rows(theme, step, room));
            }
        }
        let hidden = active.len().saturating_sub(SHOWN_RUNS);
        if hidden > 0 {
            let more = match hidden {
                1 => tr!("  … +1 more agent running").to_string(),
                many => tr!("  … +{} more agents running", many),
            };
            out.push(theme.dim(&more));
        }
        out
    }

    fn active(&self) -> impl Iterator<Item = &Run> {
        self.runs.iter().filter(|run| run.running())
    }
}

fn step_room(columns: usize) -> usize {
    columns.saturating_sub(6).max(1)
}

fn step_rows(theme: &Theme, step: &str, room: usize) -> Vec<String> {
    wrap_step(step, room)
        .iter()
        .map(|text| theme.dim(&format!("    {text}")))
        .collect()
}

fn wrap_step(step: &str, room: usize) -> Vec<String> {
    step.split('\n')
        .flat_map(|line| theme::wrap(line, room))
        .collect()
}

#[cfg(test)]
mod tests;
