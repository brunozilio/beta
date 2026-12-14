use super::{Session, split};
use crate::usage::{self, Measure, Usage};
use sdk::hook::Room;

impl<'a> Session<'a> {
    pub fn window(&self) -> u64 {
        let Ok((provider, _)) = split(&self.saved.model) else {
            return 0;
        };
        let known = self
            .models
            .iter()
            .find(|model| model.id == self.saved.model);
        let listed = known.and_then(|model| model.window);
        listed.unwrap_or_else(|| {
            self.parts
                .found(provider)
                .map_or(0, |found| found.provider.info().window)
        })
    }

    pub fn compact_at(&self) -> Option<u64> {
        let chosen = self
            .models
            .iter()
            .find(|model| model.id == self.saved.model);
        chosen
            .and_then(|model| model.capabilities.as_ref())
            .and_then(|caps| caps.auto_compact_token_limit)
    }

    pub fn usage(&self) -> Usage {
        usage::measure(&Measure {
            parts: &self.parts,
            root: &self.host.root,
            messages: &self.messages,
            reported: self.used,
            window: self.window(),
        })
    }

    pub(super) fn room(&self) -> Room {
        Room {
            used: self.used,
            window: self.window(),
            compact_at: self.compact_at(),
        }
    }
}
