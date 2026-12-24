use crate::hub;
use crate::machine::Programs;
use json::Value;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const LIFE: Duration = Duration::from_secs(300);
const TOKEN: [&str; 5] = ["gh", "auth", "token", "--hostname", "github.com"];

#[derive(Debug, Clone, PartialEq)]
pub enum Account {
    In(Value),
    Out,
    Unsure,
}

#[derive(Default)]
pub struct Known(Mutex<Option<(Instant, Account)>>);

fn left(programs: &Programs, why: &str) -> bool {
    why.contains("HTTP 401") || !programs.run(&TOKEN, Path::new("/")).ok
}

impl Known {
    fn kept(&self) -> MutexGuard<'_, Option<(Instant, Account)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn renewed(&self, programs: &Programs) -> Account {
        let found = match hub::user(programs) {
            Ok(who) => Account::In(who),
            Err(why) if left(programs, &why) => Account::Out,
            Err(_) => Account::Unsure,
        };
        let mut kept = self.kept();
        let found = match (found, kept.take()) {
            (Account::Unsure, Some((_, before))) => before,
            (found, _) => found,
        };
        *kept = Some((Instant::now(), found.clone()));
        found
    }

    pub fn found(&self, programs: &Programs) -> Account {
        self.found_within(programs, LIFE)
    }

    pub(super) fn found_within(&self, programs: &Programs, life: Duration) -> Account {
        let kept = self.kept().clone();
        match kept {
            Some((at, account)) if at.elapsed() < life => account,
            _ => self.renewed(programs),
        }
    }
}
