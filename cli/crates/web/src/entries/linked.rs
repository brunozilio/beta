use super::{Entries, Entry, KEY, Kind, kind, now};
use crate::links::Link;

impl Entries {
    pub fn links(&self, person: &str, keys: bool) -> Vec<(Link, u64)> {
        let now = now();
        let theirs = self
            .held
            .values()
            .filter(|each| each.principal.id == person && each.until > now);
        let keys = |each: &&Entry| (kind(each) == Kind::Key) == keys;
        let kept = theirs.filter(keys).filter_map(|each| {
            let link = each.link.as_ref();
            let link = link.filter(|link| link.renews || link.client == KEY)?;
            Some((link.clone(), each.made))
        });
        let mut found: Vec<(Link, u64)> = kept.collect();
        found.sort_by(|a, b| (b.1, &a.0.id).cmp(&(a.1, &b.0.id)));
        found
    }

    pub fn unlink(&mut self, person: &str, link: &str) -> bool {
        let before = self.held.len();
        self.held.retain(|_, each| {
            let same = each.link.as_ref().is_some_and(|each| each.id == link);
            !(same && each.principal.id == person)
        });
        let ended = self.held.len() < before;
        if ended {
            self.keep();
        }
        ended
    }

    pub fn disconnect(&mut self, link: &str) {
        let before = self.held.len();
        self.held.retain(|_, each| {
            let same = each.link.as_ref().is_some_and(|each| each.id == link);
            !(same && kind(each) == Kind::App)
        });
        if self.held.len() < before {
            self.keep();
        }
    }
}
