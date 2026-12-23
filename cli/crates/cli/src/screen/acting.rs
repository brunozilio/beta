use super::{Screen, Ui};
use crate::trail::Trail;
use remote::audit::By;
use std::io::Write;
use std::sync::Arc;
use ui::terminal::Event;

impl<W: Write + Send + 'static> Screen<W> {
    pub fn trailed(&self, trail: Arc<Trail>) {
        let _ = self.trail.set(trail);
    }

    pub fn trail(&self) -> Option<&Arc<Trail>> {
        self.trail.get()
    }

    pub fn woken(&self, by_itself: bool) {
        if let Some(trail) = self.trail() {
            trail.woken(by_itself);
        }
    }

    pub(super) fn person(&self, who: Option<u64>) -> By {
        let known = who.and_then(|phone| self.remote.person(phone));
        known.unwrap_or_else(|| By::owner("terminal"))
    }

    pub fn acting(&self, who: Option<u64>) {
        self.by(self.person(who));
    }

    pub(super) fn by(&self, by: By) {
        if let Some(trail) = self.trail() {
            trail.acting(by);
        }
    }

    pub(super) fn note(&self, did: &str, fields: &[(&str, &str)]) {
        if let Some(trail) = self.trail() {
            trail.note(did, fields);
        }
    }

    pub(super) fn heard(&self, who: Option<u64>, event: &Event) {
        let modes = builtin::modes::listed();
        let (did, mode) = match event {
            Event::Line(_) | Event::Draft(_) | Event::Eof | Event::Tick => return,
            Event::Ask(_) => ("shell ask", ""),
            Event::CycleMode(at) => ("mode", modes.get(*at).map_or("", |(name, _)| *name)),
            Event::Rewind => ("rewind", ""),
            Event::Sessions => ("sessions", ""),
            Event::Unqueue => ("unqueue", ""),
            Event::Interrupt => ("cancel", ""),
        };
        self.acting(who);
        self.note(did, &[("mode", mode)]);
    }

    pub(super) fn glanced(&self, who: Option<u64>, line: &str) {
        self.acting(who);
        if let Some(trail) = self.trail() {
            trail.beside(line);
        }
    }

    pub(super) fn dialogued(&self, title: &str) {
        if let Some(trail) = self.trail() {
            trail.dialog(title);
        }
    }

    pub(super) fn asking(&self, title: &str) -> Ui<W> {
        self.dialogued(title);
        self.commanding()
    }
}
