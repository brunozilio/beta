use super::{Held, MINUTE, Phase, When, Wish, answered_by_a_person};
use crate::board::Board;
use crate::machine::now;
use crate::people::Person;
use std::ops::Range;
use std::sync::{Arc, Weak};
use std::thread;

const HOUR: u64 = 60 * MINUTE;
const AGAIN: u64 = 20 * HOUR;
pub(super) const PATIENCE: u64 = 2 * HOUR;
pub(super) const HOLD: u64 = HOUR;
const NIGHT: Range<i64> = 3..5;

fn parts(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse().ok();
    let found = [next()?, next()?, next()?];
    parts.next().is_none().then_some(found)
}

pub(super) fn newer(found: &str, current: &str) -> bool {
    parts(found).is_some_and(|found| parts(current).is_some_and(|current| found > current))
}

pub(super) fn night(now: u64, offset: i64) -> bool {
    let minutes = (now / MINUTE) as i64 - offset;
    NIGHT.contains(&minutes.div_euclid(60).rem_euclid(24))
}

impl Held {
    fn waits(&mut self, idle: bool, now: u64) {
        if !idle || self.due == 0 || self.due + PATIENCE + HOLD <= now {
            self.due = if idle { now } else { 0 };
        }
        self.holding = idle && self.due + PATIENCE <= now;
    }
}

impl Board {
    pub(super) fn looks(&self) {
        let Some(port) = self.updating.port.get() else {
            return;
        };
        self.updating.held().looked = now();
        let found = port.newest();
        let mut held = self.updating.held();
        match found {
            Ok(latest) if parts(&latest.tag).is_some() => {
                held.newest = latest.tag.trim_start_matches('v').to_string();
                held.news = latest.news;
                held.unread = String::new();
            }
            Ok(_) => held.unread = "the latest release has no version".to_string(),
            Err(why) => held.unread = why,
        }
    }

    fn due(&self, now: u64) -> Option<(When, i64)> {
        let port = self.updating.port.get()?;
        let when = {
            let held = self.updating.held();
            let kept = &held.kept;
            let tried = kept.tried == held.newest && now < kept.at + AGAIN;
            let free = held.phase == Phase::Quiet && held.wish == Wish::Unsaid;
            let due = kept.on && !tried && free && newer(&held.newest, &port.current());
            due.then_some((kept.when, kept.offset))
        };
        when.filter(|_| port.ready())
    }

    pub(super) fn wants(&self, now: u64) -> bool {
        let due = self.due(now);
        let idle = matches!(due, Some((When::Idle, _)));
        self.updating.held().waits(idle, now);
        match due {
            None => false,
            Some((When::Idle, _)) => self.working_but(answered_by_a_person) == 0,
            Some((When::Night, offset)) => night(now, offset),
        }
    }

    pub(crate) fn turned_to_updates(self: &Arc<Self>) {
        let now = now();
        self.updating.lapsed(now);
        let wanted = self.wants(now);
        self.settles();
        let ready = || self.updating.port.get().is_some_and(|port| port.ready());
        if self.updating.held().looked + HOUR < now && ready() {
            self.updating.held().looked = now;
            let board: Weak<Board> = Arc::downgrade(self);
            thread::spawn(move || {
                if let Some(board) = board.upgrade() {
                    board.looks();
                }
            });
        }
        if wanted && self.asks_to_update().is_ok() {
            (self.noted)(&Person::server(), "update start", &[]);
        }
    }
}
