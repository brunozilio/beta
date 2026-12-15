use super::flow::Source;
use super::{Fold, Laid, Terminal};
use crate::safe;
use std::io::Write;
use std::sync::Arc;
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

    pub(super) fn print_laid(&mut self, laid: Laid) -> Result<(), String> {
        self.end_stream()?;
        self.add(Source::Laid(Arc::new(move |columns| {
            format!("\n{}", laid(columns))
        })))?;
        self.refresh()
    }

    pub fn mark(&self) -> usize {
        self.flow.entries.len()
    }

    pub fn retract(&mut self, at: usize) -> Result<(), String> {
        if at < self.flow.dumped || at >= self.flow.entries.len() {
            return Ok(());
        }
        if self.stream.open && at <= self.stream.at + 1 {
            self.stream.open = false;
            self.stream.partial.clear();
        }
        self.cut(at);
        self.folds.retain(|fold| fold.entry < at);
        self.calls.retain(|call| call.1 <= at);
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
        self.called(name);
        Ok(())
    }

    pub fn print_call_laid(&mut self, name: &str, laid: Laid) -> Result<(), String> {
        self.print_laid(laid)?;
        self.called(name);
        Ok(())
    }

    fn called(&mut self, name: &str) {
        if self.keys.is_some() {
            self.calls.push((name.to_string(), self.flow.entries.len()));
        }
    }

    pub fn attach_result(&mut self, name: &str, short: &str, full: &str) -> Result<(), String> {
        let full = (short != full).then(|| Source::text(full));
        self.result(name, Source::text(short), full)
    }

    pub fn attach_result_laid(&mut self, name: &str, laid: Laid) -> Result<(), String> {
        self.result(name, Source::Laid(laid), None)
    }

    fn result(&mut self, name: &str, short: Source, full: Option<Source>) -> Result<(), String> {
        self.end_stream()?;
        self.stop_running();
        let called = self.calls.iter().position(|(call, _)| call == name);
        let at = called.map(|index| self.calls.remove(index).1);
        let Some(at) = at.filter(|at| *at <= self.flow.entries.len() && self.interactive) else {
            return self.folded(short, full);
        };
        self.insert(at, short);
        for call in self.calls.iter_mut().filter(|call| call.1 >= at) {
            call.1 += 1;
        }
        for fold in self.folds.iter_mut().filter(|fold| fold.entry >= at) {
            fold.entry += 1;
        }
        if self.stream.at >= at {
            self.stream.at += 1;
        }
        if self.flow.dumped > at {
            self.flow.dumped += 1;
        }
        self.folds.extend(full.map(|full| Fold { entry: at, full }));
        self.refresh()
    }

    pub fn attach_folded(&mut self, short: &str, full: &str) -> Result<(), String> {
        self.end_stream()?;
        let full = (short != full).then(|| Source::text(full));
        self.folded(Source::text(short), full)
    }

    fn folded(&mut self, short: Source, full: Option<Source>) -> Result<(), String> {
        let entry = self.flow.entries.len();
        self.add(short)?;
        if self.flow.entries.len() > entry {
            self.folds.extend(full.map(|full| Fold { entry, full }));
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
        self.replace(fold.entry, fold.full);
    }

    pub(super) fn expand_clicked(&mut self, row: usize) -> bool {
        let room = self.room(self.input_box().len());
        let total = self.transcript.len() + usize::from(self.partial_line().is_some());
        let end = total - self.scroll.min(total.saturating_sub(room));
        let at = end.saturating_sub(room) + row;
        if row >= room || at >= end {
            return false;
        }
        let hit = self.folds.iter().position(|fold| {
            let first = self.row_of(fold.entry);
            let rows = self
                .flow
                .entries
                .get(fold.entry)
                .map_or(0, |entry| entry.rows);
            (first..first + rows).contains(&at)
        });
        if let Some(index) = hit {
            self.expand_fold(index);
        }
        hit.is_some()
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.end_stream()?;
        self.transcript.clear();
        self.flow.entries.clear();
        self.folds.clear();
        self.calls.clear();
        self.scroll = 0;
        self.flow.dumped = 0;
        self.refresh()
    }
}
