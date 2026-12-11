use super::{Session, split};
use crate::usage::{self, Measure, Usage};
use std::sync::atomic::Ordering;

const LIMIT_SHARE: u64 = 90;
const BUDGET_SHARE: u64 = 75;
const KEEP_DIVISOR: u64 = 4;
const MASK_SHARE: u64 = 50;
const GAIN_SHARE: u64 = 10;
const LAST_SHARE: u64 = 95;

pub(super) struct Room {
    pub(super) used: u64,
    pub(super) limit: u64,
    pub(super) mask: u64,
    pub(super) gain: u64,
    pub(super) keep: u64,
    pub(super) budget: u64,
}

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
                .provider(provider)
                .map_or(0, |found| found.info().window)
        })
    }

    pub fn usage(&self) -> Usage {
        let window = self.window();
        usage::measure(&Measure {
            parts: &self.parts,
            mode: self.mode.load(Ordering::SeqCst),
            root: &self.host.root,
            messages: &self.messages,
            reported: self.used,
            window,
            limit: self.room().limit.min(window),
        })
    }

    pub(super) fn budget(&self) -> u64 {
        self.window() * BUDGET_SHARE / 100
    }

    pub(super) fn room(&self) -> Room {
        let window = self.window();
        let chosen = self
            .models
            .iter()
            .find(|model| model.id == self.saved.model);
        let given = chosen
            .and_then(|model| model.capabilities.as_ref())
            .and_then(|caps| caps.auto_compact_token_limit);
        let editing = self.saved.context_editing;
        let limit = match window {
            0 => u64::MAX,
            _ if editing => window / 100 * LAST_SHARE,
            _ => given.unwrap_or(window * LIMIT_SHARE / 100),
        };
        Room {
            used: self.used,
            limit,
            mask: match editing {
                true => u64::MAX,
                false => limit / 100 * MASK_SHARE,
            },
            gain: limit / 100 * GAIN_SHARE,
            keep: window / KEEP_DIVISOR,
            budget: self.budget(),
        }
    }
}
