use super::Screen;
use crate::trail::Trail;
use remote::audit::By;
use std::io::Write;
use std::sync::Arc;

impl<W: Write + Send + 'static> Screen<W> {
    pub fn trailed(&self, trail: Arc<Trail>) {
        let _ = self.trail.set(trail);
    }

    pub fn trail(&self) -> Option<&Arc<Trail>> {
        self.trail.get()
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

    pub fn cycled(&self, who: Option<u64>, mode: usize) -> Result<(), String> {
        let modes = builtin::modes::listed();
        let name = modes.get(mode).map_or("", |(name, _)| *name);
        self.acting(who);
        self.note("mode", &[("mode", name)]);
        self.moved(mode)
    }

    pub(super) fn interrupted(&self, who: Option<u64>) {
        self.cancel(true);
        self.acting(who);
        self.note("cancel", &[]);
    }
}
