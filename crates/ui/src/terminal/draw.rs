use super::reader::spawn_reader;
use super::selection::ordered;
use super::{
    ASK_BACKGROUND, BASE_ROWS, BOTTOM_ROWS, GUTTER, PASTE_OFF, PASTE_ON, QUICK, REVEAL,
    REVEAL_STEP_MS, THOUGHT_ROWS, TICK, TITLE_RESTORE, TITLE_SAVE, Terminal,
};
use crate::safe;
use crate::screen::{ENTER, LEAVE};
use crate::theme;
use crate::tty;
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
        let text = &safe::styled(text);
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
        if self.keys.is_none() || self.held {
            return Ok(());
        }
        self.poll_jobs();
        self.drawn = Instant::now();
        if !self.mirror {
            let (columns, rows) = tty::size();
            self.screen.resize(columns, rows);
        }
        let open = self.dialog.is_some() || self.completion().is_some();
        self.reveal = match (open, self.reveal) {
            (true, None) if self.motion && !self.closed.any() => Some(Instant::now()),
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
        let leave = format!("{PASTE_OFF}{LEAVE}{TITLE_RESTORE}");
        self.raw = Some(tty::enter_raw(&leave)?);
        self.keys = Some(spawn_reader());
        self.emit(&format!("{TITLE_SAVE}{ENTER}{PASTE_ON}{ASK_BACKGROUND}"))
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
        if let Some(dialog) = self.dialog.as_ref().filter(|dialog| !dialog.panel) {
            let sized = dialog.sized(&self.theme, self.columns(), self.screen.rows());
            let lines = self.revealed(sized);
            let (row, column) = dialog.cursor().filter(|(row, _)| *row < lines.len())?;
            let top = (self.screen.rows() + row).checked_sub(lines.len())?;
            return Some((top, column));
        }
        if self.dialog.is_some() || self.kept.is_some() || self.tracker.open() {
            return None;
        }
        let (lines, at) = self.input();
        let below = self.under_input();
        let top = self.screen.rows().checked_sub(lines.len() + below)?;
        at.map(|(row, column)| (top + row, column))
    }

    pub(super) fn room(&self, input_rows: usize) -> usize {
        self.screen.rows().saturating_sub(
            input_rows
                + BASE_ROWS
                + self.queued.len()
                + self.live.height(self.columns().saturating_sub(1))
                + self.observer_rows().len()
                + self.task_rows().len()
                + self.agent_list().len()
                + BOTTOM_ROWS,
        )
    }

    pub(super) fn under_input(&self) -> usize {
        1 + self.agent_list().len() + BOTTOM_ROWS
    }

    pub(super) fn frame(&self) -> Vec<String> {
        let mut frame = self.layout();
        let Some((from, to)) = self.selection.map(ordered) else {
            return frame;
        };
        if from == to {
            return frame;
        }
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
        let agents = self.agent_list();
        let menu_end = rows.saturating_sub(input.len() + self.under_input());
        let mut frame = self.history_rows(self.room(input.len()));
        let filled = frame.len();
        frame.resize(rows, String::new());
        if let Some(dialog) = self.dialog.as_ref().or(self.kept.as_ref()) {
            let lines = dialog.sized(&self.theme, self.columns(), rows);
            overlay(&mut frame, rows, self.revealed(lines));
            return frame;
        }
        if let Some((lines, _)) = self.board_rows() {
            overlay(&mut frame, rows, lines);
            return frame;
        }
        let mut base = self.flash_gap(frame[..filled].last());
        base.push(self.scroll_hint());
        base.extend(
            self.live
                .lines(&self.theme, self.columns().saturating_sub(1)),
        );
        base.extend(self.running_rows());
        base.extend(self.observer_rows());
        base.push(self.status_row());
        base.extend(self.task_rows());
        base.extend(self.queued_rows());
        let mut bottom = input;
        bottom.push(self.footer());
        bottom.extend(agents);
        bottom.resize(bottom.len() + BOTTOM_ROWS, String::new());
        let live_end = (filled + base.len()).min(rows.saturating_sub(bottom.len()));
        overlay(&mut frame, live_end, base);
        overlay(&mut frame, rows, bottom);
        overlay(&mut frame, menu_end, self.revealed(self.menu_block()));
        frame
    }

    fn flash_gap(&self, last: Option<&String>) -> Vec<String> {
        let spoken = last.is_some_and(|row| !toolbox::ansi::strip(row).trim().is_empty());
        if self.flashing().is_some() && spoken {
            vec![String::new()]
        } else {
            Vec::new()
        }
    }

    pub(super) fn history_rows(&self, room: usize) -> Vec<String> {
        if let Some(rows) = self.agent_history(room) {
            return rows;
        }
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
}

fn overlay(frame: &mut [String], end: usize, lines: Vec<String>) {
    let end = end.min(frame.len());
    let skip = lines.len().saturating_sub(end);
    let start = end - (lines.len() - skip);
    for (slot, line) in frame[start..end]
        .iter_mut()
        .zip(lines.into_iter().skip(skip))
    {
        *slot = line;
    }
}
