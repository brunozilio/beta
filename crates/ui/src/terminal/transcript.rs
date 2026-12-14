use super::{Fold, Terminal};
use crate::safe;
use crate::theme;
use std::io::Write;
use std::time::Instant;
use words::tr;

impl<W: Write> Terminal<W> {
    pub fn print(&mut self, text: &str) -> Result<(), String> {
        self.end_stream()?;
        self.put(&format!("\n{text}"))?;
        self.refresh()
    }

    pub fn attach(&mut self, text: &str) -> Result<(), String> {
        self.end_stream()?;
        self.put(text)?;
        self.refresh()
    }

    pub fn mark(&self) -> usize {
        self.transcript.len()
    }

    pub fn retract(&mut self, at: usize) -> Result<(), String> {
        let end = self.transcript.len();
        if at < self.dumped || at >= end {
            return Ok(());
        }
        self.transcript.truncate(at);
        self.folds.retain(|fold| fold.at + fold.rows <= at);
        self.calls.retain(|call| call.1 <= at);
        self.scroll = self.scroll.saturating_sub(end - at);
        self.refresh()
    }

    pub fn flash(&mut self, text: &str) -> Result<(), String> {
        if self.keys.is_none() {
            return self.attach(text);
        }
        self.flash = Some((safe::styled(text), Instant::now()));
        self.refresh()
    }

    pub fn print_call(&mut self, name: &str, text: &str) -> Result<(), String> {
        self.print(text)?;
        if self.keys.is_some() {
            self.calls.push((name.to_string(), self.transcript.len()));
        }
        Ok(())
    }

    pub fn attach_result(&mut self, name: &str, short: &str, full: &str) -> Result<(), String> {
        self.end_stream()?;
        self.stop_running();
        let Some(index) = self.calls.iter().position(|(call, _)| call == name) else {
            return self.attach_folded(short, full);
        };
        let (_, at) = self.calls.remove(index);
        if at > self.transcript.len() {
            return self.attach_folded(short, full);
        }
        let rows = self.insert_rows(at, short);
        if short != full {
            let full = full.to_string();
            self.folds.push(Fold { at, rows, full });
        }
        self.refresh()
    }

    pub(super) fn insert_rows(&mut self, at: usize, text: &str) -> usize {
        let columns = self.columns();
        let rows: Vec<String> = text
            .split('\n')
            .flat_map(|row| theme::hang(row, columns))
            .collect();
        let count = rows.len();
        self.transcript.splice(at..at, rows);
        for call in self.calls.iter_mut().filter(|call| call.1 >= at) {
            call.1 += count;
        }
        for fold in self.folds.iter_mut().filter(|fold| fold.at >= at) {
            fold.at += count;
        }
        if self.scroll > 0 {
            self.scroll += count;
        }
        count
    }

    pub fn attach_folded(&mut self, short: &str, full: &str) -> Result<(), String> {
        self.end_stream()?;
        let at = self.transcript.len();
        self.put(short)?;
        if short != full {
            let rows = self.transcript.len() - at;
            let full = full.to_string();
            self.folds.push(Fold { at, rows, full });
        }
        self.refresh()
    }

    pub(super) fn expand(&mut self) {
        if self.folds.is_empty() {
            self.flash = Some((tr!("Nothing to expand").to_string(), Instant::now()));
            return;
        }
        self.expand_fold(self.folds.len() - 1);
    }

    pub(super) fn expand_fold(&mut self, index: usize) {
        let fold = self.folds.remove(index);
        let end = fold.at + fold.rows;
        if end > self.transcript.len() {
            return;
        }
        let columns = self.columns();
        let rows: Vec<String> = fold
            .full
            .split('\n')
            .flat_map(|row| theme::hang(row, columns))
            .collect();
        let count = rows.len();
        self.transcript.splice(fold.at..end, rows);
        for later in self.folds.iter_mut().filter(|later| later.at >= end) {
            later.at = later.at - fold.rows + count;
        }
        for call in self.calls.iter_mut().filter(|call| call.1 >= end) {
            call.1 = call.1 - fold.rows + count;
        }
        if self.stream.at >= end {
            self.stream.at = self.stream.at - fold.rows + count;
        }
        if self.scroll > 0 {
            self.scroll = (self.scroll + count).saturating_sub(fold.rows);
        }
    }

    pub(super) fn expand_clicked(&mut self, row: usize) -> bool {
        let room = self.room(self.input_box().len());
        let total = self.transcript.len() + usize::from(self.partial_line().is_some());
        let end = total - self.scroll.min(total.saturating_sub(room));
        let at = end.saturating_sub(room) + row;
        if row >= room || at >= end {
            return false;
        }
        let hit = self
            .folds
            .iter()
            .position(|fold| (fold.at..fold.at + fold.rows).contains(&at));
        if let Some(index) = hit {
            self.expand_fold(index);
        }
        hit.is_some()
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.end_stream()?;
        self.transcript.clear();
        self.folds.clear();
        self.calls.clear();
        self.scroll = 0;
        self.dumped = 0;
        self.refresh()
    }
}
