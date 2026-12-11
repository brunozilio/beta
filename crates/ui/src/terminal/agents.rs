use super::tasks::Focus;
use super::{Event, Terminal};
use crate::board;
use crate::editor::Line;
use crate::keys::Key;
use crate::live::Run;
use crate::theme::{self, POINTER};
use std::io::Write;
use std::time::Instant;
use sys::tr;

const MAIN: &str = "main";
const AGENT_ROWS: usize = 5;
const VIEWED: &str = "●";
const OTHER: &str = "○";

impl<W: Write> Terminal<W> {
    pub(super) fn listed(&self) -> Vec<usize> {
        let viewing = self.tracker.viewing;
        let runs = self.live.runs().iter();
        runs.filter(|run| run.running() || Some(run.serial) == viewing)
            .map(|run| run.serial)
            .collect()
    }

    pub(super) fn viewed(&self) -> Option<&Run> {
        self.tracker
            .viewing
            .and_then(|serial| self.live.find(serial))
    }

    pub(super) fn view_agent(&mut self, serial: Option<usize>) {
        self.tracker.viewing = serial;
        self.tracker.scroll = 0;
        self.tracker.focus = Focus::Input;
        let listed = self.listed();
        self.tracker.chosen = serial
            .and_then(|serial| listed.iter().position(|each| *each == serial))
            .map_or(0, |at| at + 1);
    }

    pub(super) fn focus_down(&mut self) -> bool {
        if self.pill().is_some() {
            self.tracker.focus = Focus::Pill;
        } else if !self.listed().is_empty() {
            self.tracker.focus = Focus::Agents;
        } else {
            return false;
        }
        true
    }

    pub(super) fn focus_key(&mut self, key: &Key) -> Option<Option<Event>> {
        match (self.tracker.focus, key) {
            (Focus::Input, _) | (_, Key::Interrupt) => return None,
            (Focus::Pill, Key::Enter) => self.open_board(),
            (Focus::Pill, Key::Down) if !self.listed().is_empty() => {
                self.tracker.focus = Focus::Agents;
            }
            (Focus::Pill, Key::Down) => {}
            (Focus::Agents, Key::Up) if self.tracker.chosen == 0 => {
                let pill = self.pill().is_some();
                self.tracker.focus = if pill { Focus::Pill } else { Focus::Input };
            }
            (Focus::Agents, Key::Up) => self.select_agent(self.tracker.chosen - 1),
            (Focus::Agents, Key::Down) => self.select_agent(self.tracker.chosen + 1),
            (_, Key::Left | Key::Right) => {}
            (_, Key::Up | Key::Escape | Key::Enter) => self.tracker.focus = Focus::Input,
            _ => {
                self.tracker.focus = Focus::Input;
                return None;
            }
        }
        Some(None)
    }

    fn select_agent(&mut self, at: usize) {
        let listed = self.listed();
        let at = at.min(listed.len());
        let serial = at.checked_sub(1).and_then(|at| listed.get(at)).copied();
        self.view_agent(serial);
        self.tracker.focus = Focus::Agents;
        self.tracker.chosen = at;
    }

    pub(super) fn leave_agent(&mut self) -> bool {
        self.line.text.is_empty() && self.tracker.viewing.take().is_some()
    }

    pub(super) fn tell(&mut self, text: &str) -> Option<Option<Event>> {
        let run = self.viewed()?;
        if text.trim().is_empty() {
            return Some(None);
        }
        let (serial, id, label) = (run.serial, run.id.clone(), run.label.clone());
        if !run.running() || run.agent.is_empty() {
            self.flash = Some((
                tr!("{} has finished; ask the main agent to continue it", label),
                Instant::now(),
            ));
            return Some(None);
        }
        if let Some(background) = self.tracker.background.as_ref() {
            background.tell_agent(&id, text.trim());
        }
        self.live.told(serial, text.trim());
        self.line = Line::default();
        self.tracker.scroll = 0;
        Some(None)
    }

    pub(super) fn agent_history(&self, room: usize) -> Option<Vec<String>> {
        let run = self.viewed()?;
        let rows = self.agent_rows(run);
        let total = rows.len();
        let end = total - self.tracker.scroll.min(total.saturating_sub(room));
        Some(rows[end.saturating_sub(room)..end].to_vec())
    }

    fn agent_rows(&self, run: &Run) -> Vec<String> {
        let columns = self.columns().saturating_sub(super::TEXT_INDENT);
        board::transcript(&self.theme, run, columns)
    }

    pub(super) fn agent_scrolled(&mut self, room: usize, delta: isize) -> bool {
        let Some(run) = self.viewed() else {
            return false;
        };
        let most = self.agent_rows(run).len().saturating_sub(room);
        let scroll = self.tracker.scroll.saturating_add_signed(delta);
        self.tracker.scroll = scroll.min(most);
        true
    }

    pub(super) fn placeholder(&self) -> Option<String> {
        let run = self.viewed()?;
        Some(tr!("Message @{}…", agent_name(run)))
    }

    pub(super) fn titled(&self, top: &str) -> String {
        let Some(run) = self.viewed() else {
            return self.modeled(top);
        };
        let width = theme::width(top);
        let label = theme::clip(&run.label, width.saturating_sub(8));
        let tag = self.theme.inverse(&format!(" {label} "));
        let dashes = width.saturating_sub(theme::width(&label) + 5);
        let rule = |count: usize| self.theme.accent(&"─".repeat(count));
        format!(
            "{}{}{tag}{}{}",
            self.theme.accent("╭"),
            rule(dashes),
            rule(1),
            self.theme.accent("╮")
        )
    }

    fn modeled(&self, top: &str) -> String {
        let width = theme::width(top);
        if self.model.is_empty() || width < 12 {
            return top.to_string();
        }
        let label = theme::clip(&self.model, width.saturating_sub(8));
        let dashes = width.saturating_sub(theme::width(&label) + 5);
        let edge = |text: &str| self.theme.tone(self.edge(), text);
        let rule = |count: usize| edge(&"─".repeat(count));
        format!(
            "{}{} {} {}{}",
            edge("╭"),
            rule(dashes),
            self.theme.dim(&label),
            rule(1),
            edge("╮")
        )
    }

    pub(super) fn agent_list(&self) -> Vec<String> {
        let listed = self.listed();
        if listed.is_empty() {
            return Vec::new();
        }
        let mut rows = vec![String::new(), self.agent_row(0, MAIN, "", "")];
        let around = self.tracker.chosen.saturating_sub(1);
        let window = theme::window_around(listed.len(), around, AGENT_ROWS);
        let hidden = listed.len() - window.len();
        for (at, serial) in listed
            .iter()
            .enumerate()
            .skip(window.start)
            .take(window.len())
        {
            if let Some(run) = self.live.find(*serial) {
                let stats = tr!(
                    "{} · ↓ {} tokens",
                    elapsed(run.seconds()),
                    theme::format_tokens(run.tokens())
                );
                rows.push(self.agent_row(at + 1, agent_name(run), &run.label, &stats));
            }
        }
        if hidden > 0 {
            let more = tr!("  … +{} more · ↑/↓ to see them", hidden);
            rows.push(self.theme.dim(&more));
        }
        rows
    }

    fn agent_row(&self, at: usize, name: &str, label: &str, stats: &str) -> String {
        let viewing = match self.tracker.viewing {
            None => at == 0,
            Some(serial) => self.listed().get(at.wrapping_sub(1)) == Some(&serial),
        };
        let selected = self.tracker.focus == Focus::Agents && self.tracker.chosen == at;
        let dot = if viewing { VIEWED } else { OTHER };
        let width = self.columns().saturating_sub(5);
        let label = theme::clip(
            label,
            width.saturating_sub(theme::width(name) + theme::width(stats) + 6),
        );
        let left = format!("{dot} {name}  {label}");
        let line = theme::spread(&left, &self.theme.dim(stats), width);
        match (selected, viewing) {
            (true, _) => self
                .theme
                .accent(&self.theme.bold(&format!("{POINTER} {line}"))),
            (false, true) => format!("  {}", self.theme.bold(&line)),
            (false, false) => format!("  {line}"),
        }
    }

    pub(super) fn select_hint(&self) -> Option<String> {
        (self.tracker.focus == Focus::Agents).then(|| {
            self.theme
                .dim(&format!("  {}", tr!("↑/↓ to select · enter to return")))
        })
    }
}

fn agent_name(run: &Run) -> &str {
    if run.agent.is_empty() {
        "agent"
    } else {
        &run.agent
    }
}

fn elapsed(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds}s"),
        _ => format!("{}m {}s", seconds / 60, seconds % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::elapsed;

    #[test]
    fn elapsed_time_is_said_in_seconds_then_minutes_and_seconds() {
        assert_eq!(elapsed(8), "8s");
        assert_eq!(elapsed(60), "1m 0s");
        assert_eq!(elapsed(135), "2m 15s");
    }
}
