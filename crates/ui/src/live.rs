use std::time::Instant;

use super::theme::{self, BRANCH, STAR, Theme};

const SHOWN_STEPS: usize = 3;

struct Run {
    label: String,
    steps: Vec<String>,
    count: usize,
    tokens: u64,
    started: Instant,
}

impl Run {
    fn new(label: &str) -> Run {
        Run {
            label: label.to_string(),
            steps: Vec::new(),
            count: 0,
            tokens: 0,
            started: Instant::now(),
        }
    }

    fn stats(&self) -> String {
        format!(
            "{} · {} tokens · {}s",
            theme::plural(self.count, "tool use"),
            theme::format_tokens(self.tokens),
            self.started.elapsed().as_secs()
        )
    }
}

#[derive(Default)]
pub struct Live {
    runs: Vec<Run>,
}

impl Live {
    pub fn start(&mut self, label: &str) {
        self.runs.push(Run::new(label));
    }

    fn run(&mut self, label: &str) -> &mut Run {
        let at = match self.runs.iter().position(|run| run.label == label) {
            Some(at) => at,
            None => {
                self.runs.push(Run::new(label));
                self.runs.len() - 1
            }
        };
        &mut self.runs[at]
    }

    pub fn step(&mut self, label: &str, step: &str) {
        let run = self.run(label);
        run.count += 1;
        run.steps.push(step.to_string());
        if run.steps.len() > SHOWN_STEPS {
            run.steps.remove(0);
        }
    }

    pub fn tokens(&mut self, label: &str, count: u64) {
        let run = self.run(label);
        run.tokens = run.tokens.saturating_add(count);
    }

    pub fn finish(&mut self, label: &str) -> Option<String> {
        if self.runs.is_empty() {
            return None;
        }
        let at = self.runs.iter().position(|run| run.label == label);
        let run = self.runs.remove(at.unwrap_or(0));
        Some(format!("Done ({})", run.stats()))
    }

    pub fn clear(&mut self) {
        self.runs.clear();
    }

    pub fn height(&self, columns: usize) -> usize {
        let room = step_room(columns);
        self.runs
            .iter()
            .map(|run| {
                1 + run
                    .steps
                    .iter()
                    .map(|s| wrap_step(s, room).len())
                    .sum::<usize>()
            })
            .sum()
    }

    pub fn lines(&self, theme: &Theme, columns: usize) -> Vec<String> {
        let room = step_room(columns);
        let mut out = Vec::new();
        for run in &self.runs {
            let stats = theme.dim(&format!("· {}", run.stats()));
            let head = format!("{} {} {stats}", theme.accent(STAR), theme.bold(&run.label));
            out.push(theme::fit(&head, columns));
            for (index, step) in run.steps.iter().enumerate() {
                let lead = if index == 0 { BRANCH } else { " " };
                out.extend(step_rows(theme, step, lead, room));
            }
        }
        out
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
        live.start("Explore code");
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
    fn long_steps_wrap_instead_of_being_cut() {
        let mut live = Live::default();
        live.start("run");
        live.step("run", "bash(aaaa bbbb)");
        let lines = live.lines(&plain(), 16);
        assert_eq!(&lines[1..], ["  ⎿  bash(aaaa", "     bbbb)"]);
        assert_eq!(live.height(16), 3);
    }

    #[test]
    fn finish_closes_the_run_with_that_label_even_when_another_started_first() {
        let mut live = Live::default();
        live.start("one");
        live.step("two", "read(x)");
        live.step("two", "grep(y)");
        assert_eq!(
            live.finish("two"),
            Some("Done (2 tool uses · 0 tokens · 0s)".to_string())
        );
        assert_eq!(
            live.lines(&plain(), 80)[0],
            "✻ one · 0 tool uses · 0 tokens · 0s"
        );
        live.clear();
        assert_eq!(live.finish("one"), None);
        assert!(live.lines(&plain(), 80).is_empty());
    }
}
