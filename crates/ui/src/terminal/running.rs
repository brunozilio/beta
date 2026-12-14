use super::Terminal;
use crate::safe;
use crate::theme::{self, line_count};
use std::io::Write;
use words::tr;

const RUNNING_ROWS: usize = 5;
const INDENT: &str = "  ";

#[derive(Debug, Default)]
pub(super) struct Running {
    hidden: usize,
    tail: Vec<String>,
}

impl Running {
    fn of(text: &str) -> Running {
        let lines: Vec<String> = safe::text(&toolbox::ansi::as_shown(text))
            .lines()
            .map(str::to_string)
            .collect();
        let hidden = lines.len().saturating_sub(RUNNING_ROWS);
        Running {
            hidden,
            tail: lines[hidden..].to_vec(),
        }
    }
}

impl<W: Write> Terminal<W> {
    pub fn running(&mut self, text: &str) -> Result<(), String> {
        self.running = Running::of(text);
        if let Some(turn) = self.turn.as_mut() {
            turn.label = tr!("Running").to_string();
        }
        self.refresh()
    }

    pub(super) fn stop_running(&mut self) {
        self.running = Running::default();
    }

    pub(super) fn running_rows(&self) -> Vec<String> {
        let room = self.columns().saturating_sub(INDENT.len() + 1);
        let hidden =
            (self.running.hidden > 0).then(|| format!("… +{}", line_count(self.running.hidden)));
        hidden
            .into_iter()
            .chain(self.running.tail.iter().cloned())
            .map(|line| format!("{INDENT}{}", self.theme.dim(&theme::clip(&line, room))))
            .collect()
    }
}
