mod follow;

pub use follow::Fed;

use std::time::Instant;

use super::theme::{self, BRANCH, Level, STAR, Theme};
use sys::tr;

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
            End::Done => sys::tr!("Done"),
            End::Failed => sys::tr!("Failed"),
            End::Stopped => sys::tr!("Stopped"),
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
        sys::tr!(
            "{} · {} tokens · {}s",
            theme::counted(self.count, sys::tr!("1 tool use"), sys::tr!("{} tool uses")),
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
            for (index, step) in steps.iter().enumerate() {
                let lead = if index == 0 { BRANCH } else { " " };
                out.extend(step_rows(theme, step, lead, room));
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

fn step_rows(theme: &Theme, step: &str, lead: &str, room: usize) -> Vec<String> {
    wrap_step(step, room)
        .iter()
        .enumerate()
        .map(|(row, text)| {
            let lead = if row == 0 { lead } else { " " };
            theme.dim(&format!("  {lead}  {text}"))
        })
        .collect()
}

fn wrap_step(step: &str, room: usize) -> Vec<String> {
    step.split('\n')
        .flat_map(|line| theme::wrap(line, room))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Level;

    fn plain() -> Theme {
        Theme::new(Level::Plain)
    }

    #[test]
    fn steps_keep_the_last_three_and_count_all() {
        let mut live = Live::default();
        live.start("Explore code", "explore", "Explore code", "look");
        for step in ["a", "b", "c", "d"] {
            live.step("Explore code", step);
        }
        live.tokens("Explore code", 1500);
        let lines = live.lines(&plain(), 80);
        assert_eq!(lines[0], "✻ Explore code · 4 tool uses · 1.5k tokens · 0s");
        assert_eq!(&lines[1..], ["  ⎿  b", "     c", "     d"]);
        assert_eq!(live.height(80), 4);
    }

    #[test]
    fn several_agents_take_one_line_each_and_the_rest_are_counted() {
        let mut live = Live::default();
        for n in 1..=6 {
            let id = format!("agent-{n}");
            live.start(&id, "explore", &id, "");
            live.step(&id, "grep x");
        }
        let lines = live.lines(&plain(), 80);
        assert_eq!(lines.len(), 5);
        assert!(lines[0].starts_with("✻ agent-1 · 1 tool use"));
        assert!(lines[3].starts_with("✻ agent-4"));
        assert_eq!(lines[4], "  … +2 more agents running");
        assert_eq!(live.height(80), 5);
    }

    #[test]
    fn long_steps_wrap_instead_of_being_cut() {
        let mut live = Live::default();
        live.start("run", "explore", "run", "");
        live.step("run", "bash(aaaa bbbb)");
        let lines = live.lines(&plain(), 16);
        assert_eq!(&lines[1..], ["  ⎿  bash(aaaa", "     bbbb)"]);
        assert_eq!(live.height(16), 3);
    }

    #[test]
    fn finish_closes_the_run_with_that_label_even_when_another_started_first() {
        let mut live = Live::default();
        live.start("one", "explore", "one", "");
        live.step("two", "read(x)");
        live.step("two", "grep(y)");
        assert_eq!(
            live.finish("two", End::Done),
            Some("Done (2 tool uses · 0 tokens · 0s)".to_string())
        );
        assert_eq!(
            live.lines(&plain(), 80)[0],
            "✻ one · 0 tool uses · 0 tokens · 0s"
        );
        live.settle();
        assert_eq!(live.finish("one", End::Done), None);
        assert!(live.lines(&plain(), 80).is_empty());
    }

    #[test]
    fn a_finished_run_is_kept_with_what_it_said_and_how_it_ended() {
        let mut live = Live::default();
        live.start("Look", "explore", "Look", "find the proxy");
        live.said("Look", "Found ");
        live.said("Look", "it.");
        live.step("Look", "grep proxy");
        live.result("Look", true, "src/proxy.rs");
        assert_eq!(live.running(), 1);
        live.finish("Look", End::Stopped);
        assert_eq!(live.running(), 0);
        let run = live.find(1).expect("kept");
        assert_eq!(run.ended.map(|(end, _)| end), Some(End::Stopped));
        assert_eq!(
            run.entries,
            [
                Entry::Text("Found it.".to_string()),
                Entry::Step("grep proxy".to_string()),
                Entry::Result {
                    ok: true,
                    text: "src/proxy.rs".to_string()
                }
            ]
        );
    }

    #[test]
    fn what_the_person_tells_a_run_is_kept_in_its_entries() {
        let mut live = Live::default();
        live.start("Look", "explore", "Look", "");
        live.told(1, "only src");
        live.told(9, "nobody");
        assert_eq!(
            live.find(1).map(|run| run.entries.clone()),
            Some(vec![Entry::Person("only src".to_string())])
        );
    }

    #[test]
    fn a_new_run_with_a_finished_label_starts_apart_and_old_runs_are_dropped_past_the_limit() {
        let mut live = Live::default();
        live.start("Look", "explore", "Look", "");
        live.finish("Look", End::Done);
        live.start("Look", "explore", "Look", "");
        live.step("Look", "read a");
        assert_eq!(live.runs().len(), 2);
        assert!(live.runs()[0].entries.is_empty());
        for _ in 0..KEPT_RUNS {
            live.start("More", "explore", "More", "");
        }
        assert_eq!(live.runs().len(), KEPT_RUNS + 1);
        assert_eq!(live.runs()[0].serial, 2);
    }
}
