use super::tty;
use super::{
    ASK_BACKGROUND, BASE_ROWS, BUSY_FOOTER, FLASH, GUTTER, IDLE_FOOTER, INPUT_HINT, MENU_ROWS,
    OBSERVER_ICON, OBSERVER_NAME, PASTE_ON, QUICK, REVEAL, REVEAL_STEP_MS, SHINE_REST,
    SHINE_STEP_MS, SHINE_WIDTH, TASK_ROWS, THINKING, THOUGHT_ROWS, TICK, Terminal, Turn,
    editor_rows, ordered, overlay, prefix, spawn_reader, spinner_frame,
};
use crate::editor::MenuEntry;
use crate::markdown::inline;
use crate::screen::ENTER;
use crate::theme;
use crate::theme::POINTER;
use crate::theme::STAR;
use crate::theme::TodoStatus;
use crate::theme::Tone;
use std::io::Write;
use std::time::Duration;
use std::time::Instant;

impl<W: Write> Terminal<W> {
    pub(super) fn emit(&mut self, codes: &str) -> Result<(), String> {
        self.out
            .write_all(codes.as_bytes())
            .and_then(|()| self.out.flush())
            .map_err(|e| format!("cannot write to the terminal: {e}"))
    }

    pub(super) fn put(&mut self, text: &str) -> Result<(), String> {
        if !self.interactive {
            return self.emit(&format!("{text}\n"));
        }
        let columns = self.columns();
        let before = self.transcript.len();
        self.transcript
            .extend(text.split('\n').flat_map(|row| theme::hang(row, columns)));
        if self.scroll > 0 {
            self.scroll += self.transcript.len() - before;
        }
        if self.keys.is_some() {
            return Ok(());
        }
        self.dumped = self.transcript.len();
        self.emit(&format!("{text}\n"))
    }

    pub(super) fn refresh(&mut self) -> Result<(), String> {
        if self.keys.is_none() {
            return Ok(());
        }
        self.drawn = Instant::now();
        let (columns, rows) = tty::size();
        self.screen.resize(columns, rows);
        let open = self.dialog.is_some() || self.completion().is_some();
        self.reveal = match (open, self.reveal) {
            (true, None) if self.motion => Some(Instant::now()),
            (true, since) => since,
            (false, _) => None,
        };
        let pad = " ".repeat(GUTTER);
        let frame: Vec<String> = self
            .frame()
            .into_iter()
            .map(|row| format!("{pad}{row}"))
            .collect();
        let cursor = self.cursor().map(|(row, column)| (row, column + GUTTER));
        let mut codes = std::mem::take(&mut self.outbox);
        codes.push_str(&self.screen.render(&frame, cursor));
        if codes.is_empty() {
            return Ok(());
        }
        self.emit(&codes)
    }

    pub(super) fn start(&mut self) -> Result<(), String> {
        if !self.interactive || self.keys.is_some() {
            return Ok(());
        }
        self.raw = Some(tty::enter_raw()?);
        self.keys = Some(spawn_reader());
        self.emit(&format!("{ENTER}{PASTE_ON}{ASK_BACKGROUND}"))
    }

    pub(super) fn pace(&self) -> Duration {
        match self.reveal {
            Some(since) if since.elapsed() < REVEAL => QUICK,
            _ => TICK,
        }
    }

    pub(super) fn revealed(&self, mut lines: Vec<String>) -> Vec<String> {
        if let Some(since) = self.reveal {
            let steps = since.elapsed().as_millis() / REVEAL_STEP_MS;
            lines.truncate(1 + steps as usize);
        }
        lines
    }

    pub(super) fn cursor(&self) -> Option<(usize, usize)> {
        if self.dialog.is_some() {
            return None;
        }
        let (lines, at) = self.input();
        let top = self.screen.rows().checked_sub(lines.len() + 1)?;
        at.map(|(row, column)| (top + row, column))
    }

    pub(super) fn room(&self, input_rows: usize) -> usize {
        self.screen.rows().saturating_sub(
            input_rows
                + BASE_ROWS
                + self.queued.len()
                + self.live.height(self.columns().saturating_sub(1))
                + self.observer_rows().len()
                + self.task_rows().len(),
        )
    }

    pub(super) fn frame(&self) -> Vec<String> {
        let mut frame = self.layout();
        let Some((from, to)) = self.selection.map(ordered) else {
            return frame;
        };
        for (row, line) in frame.iter_mut().enumerate().take(to.0 + 1).skip(from.0) {
            let start = if row == from.0 { from.1 } else { 0 };
            let end = if row == to.0 { to.1 + 1 } else { usize::MAX };
            *line = theme::highlight(line, start, end);
        }
        frame
    }

    pub(super) fn layout(&self) -> Vec<String> {
        let rows = self.screen.rows();
        let input = self.input_box();
        let menu_end = rows.saturating_sub(input.len() + 1);
        let mut frame = self.history_rows(self.room(input.len()));
        let filled = frame.len();
        frame.resize(rows, String::new());
        if let Some(dialog) = &self.dialog {
            let lines = if dialog.panel {
                dialog.panel_lines(&self.theme, self.columns(), rows)
            } else {
                dialog.lines(&self.theme, self.columns())
            };
            overlay(&mut frame, rows, self.revealed(lines));
            return frame;
        }
        let mut base = vec![self.scroll_hint()];
        base.extend(
            self.live
                .lines(&self.theme, self.columns().saturating_sub(1)),
        );
        base.extend(self.observer_rows());
        base.push(self.status_row());
        base.extend(self.task_rows());
        base.extend(self.queued_rows());
        let mut bottom = input;
        bottom.push(self.footer());
        let live_end = (filled + base.len()).min(rows.saturating_sub(bottom.len()));
        overlay(&mut frame, live_end, base);
        overlay(&mut frame, rows, bottom);
        overlay(&mut frame, menu_end, self.revealed(self.menu_block()));
        frame
    }

    pub(super) fn history_rows(&self, room: usize) -> Vec<String> {
        let partial = self.partial_line();
        let hidden = self.hidden_thought(partial.is_some());
        let shown: Vec<&String> = self.transcript[..hidden.start]
            .iter()
            .chain(&self.transcript[hidden.end..])
            .chain(partial.as_ref())
            .collect();
        let total = shown.len();
        let end = total - self.scroll.min(total.saturating_sub(room));
        shown[end.saturating_sub(room)..end]
            .iter()
            .map(|row| (*row).clone())
            .collect()
    }

    pub(super) fn hidden_thought(&self, partial: bool) -> std::ops::Range<usize> {
        let stream = &self.stream;
        if !stream.open || !stream.thinking || self.keys.is_none() {
            return 0..0;
        }
        let first = (stream.at + 2).min(self.transcript.len());
        let keep = THOUGHT_ROWS.saturating_sub(usize::from(partial));
        let end = self.transcript.len().saturating_sub(keep).max(first);
        first..end
    }

    pub(super) fn scroll_hint(&self) -> String {
        if let Some((text, _)) = self.flash.as_ref().filter(|(_, at)| at.elapsed() < FLASH) {
            return self.theme.dim(&format!("  {text}"));
        }
        if self.scroll == 0 {
            return String::new();
        }
        let below = theme::plural(self.scroll, "row");
        self.theme
            .dim(&format!("  ↓ {below} below · page down to follow"))
    }

    pub(super) fn queued_rows(&self) -> Vec<String> {
        let room = self.columns().saturating_sub(16);
        self.queued
            .iter()
            .map(|text| {
                let first = text.lines().next().unwrap_or("");
                self.theme
                    .dim(&format!("  ⏵ queued · {}", theme::clip(first, room)))
            })
            .collect()
    }

    pub(super) fn observer_rows(&self) -> Vec<String> {
        let names = self
            .observing
            .as_ref()
            .map_or_else(Vec::new, |probe| probe());
        let room = self.columns().saturating_sub(theme::BRANCH_INDENT);
        let mut rows = Vec::new();
        for (name, thought) in &names {
            let label = match name.as_str() {
                OBSERVER_NAME => format!("{OBSERVER_ICON} Observer reviewing…"),
                _ => format!("{OBSERVER_ICON} Observer · {name} reviewing…"),
            };
            rows.push(self.theme.cyan(&label));
            let wrapped: Vec<String> = thought
                .iter()
                .flat_map(|line| theme::wrap(line, room))
                .collect();
            let tail = &wrapped[wrapped.len().saturating_sub(THOUGHT_ROWS)..];
            let lines: Vec<String> = tail.iter().map(|line| self.theme.thought(line)).collect();
            if !lines.is_empty() {
                rows.extend(
                    theme::branch(&self.theme, &lines)
                        .split('\n')
                        .map(str::to_string),
                );
            }
        }
        rows
    }

    pub(super) fn status_row(&self) -> String {
        self.turn
            .as_ref()
            .map_or(String::new(), |turn| self.status_line(turn))
    }

    pub(super) fn partial_line(&self) -> Option<String> {
        let stream = &self.stream;
        if !stream.open || stream.partial.is_empty() {
            return None;
        }
        let shown = if stream.thinking {
            self.theme.thought(&stream.partial)
        } else {
            inline(&self.theme, &stream.partial)
        };
        Some(format!("{}{shown}", prefix(stream.first)))
    }

    pub(super) fn task_rows(&self) -> Vec<String> {
        if self.turn.is_none() || self.tasks.is_empty() {
            return Vec::new();
        }
        let mut lines = theme::todo_lines(&self.theme, &self.tasks);
        let hidden = lines.len().saturating_sub(TASK_ROWS);
        lines.truncate(TASK_ROWS);
        if hidden > 0 {
            lines.push(self.theme.dim(&format!("… +{hidden} more")));
        }
        theme::branch(&self.theme, &lines)
            .split('\n')
            .map(str::to_string)
            .collect()
    }

    pub(super) fn status_line(&self, turn: &Turn) -> String {
        let elapsed = turn.started.elapsed();
        let tokens = if turn.tokens > 0 {
            format!(" · ↓ {} tokens", theme::format_tokens(turn.tokens))
        } else {
            String::new()
        };
        let current = self
            .tasks
            .iter()
            .find(|task| task.status == TodoStatus::InProgress)
            .map(|task| task.content.as_str());
        let shown = if turn.label == THINKING {
            current.unwrap_or(turn.verb)
        } else {
            turn.label.as_str()
        };
        let spinner = if self.motion {
            spinner_frame(elapsed)
        } else {
            STAR
        };
        let status = format!("{spinner} {shown}…");
        let counter = format!("({}s{tokens} · {BUSY_FOOTER})", elapsed.as_secs());
        format!(
            "{} {}",
            self.shine(&status, elapsed),
            self.theme.dim(&counter)
        )
    }

    pub(super) fn shine(&self, text: &str, elapsed: Duration) -> String {
        if !self.motion {
            return self.theme.accent(text);
        }
        let chars: Vec<char> = text.chars().collect();
        let step = (elapsed.as_millis() / SHINE_STEP_MS) as usize;
        let from = (step % (chars.len() + SHINE_REST)).min(chars.len());
        let to = (from + SHINE_WIDTH).min(chars.len());
        let part = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
        format!(
            "{}{}{}",
            self.theme.accent(&part(0, from)),
            self.theme.bold(&self.theme.accent(&part(from, to))),
            self.theme.accent(&part(to, chars.len()))
        )
    }

    pub(super) fn input_box(&self) -> Vec<String> {
        self.input().0
    }

    pub(super) fn input(&self) -> (Vec<String>, Option<(usize, usize)>) {
        let columns = self.columns().saturating_sub(1);
        let (rows, at) = editor_rows(&self.line, columns.saturating_sub(6));
        let placeholder = if self.line.text.is_empty() && self.turn.is_some() {
            let hint = theme::clip(INPUT_HINT, columns.saturating_sub(9));
            self.theme.dim(&format!(" {hint}"))
        } else {
            String::new()
        };
        let lines: Vec<String> = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let marker = if index == 0 {
                    self.theme.accent(&self.theme.bold(POINTER))
                } else {
                    " ".to_string()
                };
                format!("{marker} {row}{placeholder}")
            })
            .collect();
        let framed = theme::frame(&self.theme, &lines, columns, Tone::Dim);
        (framed, at.map(|(row, column)| (row + 1, column + 4)))
    }

    pub(super) fn footer(&self) -> String {
        let named = self
            .modes
            .get(self.mode)
            .map_or(IDLE_FOOTER, String::as_str);
        let left = match (self.mode, self.turn.is_some()) {
            (0, true) => self.theme.dim(&format!("  {BUSY_FOOTER}")),
            (0, false) => self.theme.dim(&format!("  {named}")),
            _ => format!("  {}", self.theme.accent(named)),
        };
        let right = self.theme.dim(&format!("{}  ", self.hint));
        theme::spread(&left, &right, self.columns().saturating_sub(1))
    }

    pub(super) fn menu_block(&self) -> Vec<String> {
        let Some(found) = self.completion() else {
            return Vec::new();
        };
        let rule = "─".repeat(self.columns().saturating_sub(1));
        let mut lines = vec![self.theme.dim(&rule)];
        lines.extend(self.menu_lines(&found.entries));
        lines
    }

    pub(super) fn menu_lines(&self, entries: &[MenuEntry]) -> Vec<String> {
        let room = self.columns().saturating_sub(30).max(10);
        theme::window_around(entries.len(), self.menu_index, MENU_ROWS)
            .map(|row| {
                let entry = &entries[row];
                let name = format!("{:<23}", entry.name);
                let about = theme::clip(&entry.description, room);
                if row == self.menu_index {
                    let text = format!("{POINTER} {name} {about}");
                    self.theme.accent(&self.theme.bold(&text))
                } else {
                    format!("  {name} {}", self.theme.dim(&about))
                }
            })
            .collect()
    }
}
