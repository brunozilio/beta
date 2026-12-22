use crate::entries::{Entries, Entry, now};
use crate::links::Link;
use crate::oauth::Promise;
use crate::passkeys::Questions;
use access::{Admitted, Identity, Ledger, Passkeys, Principal};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const BYTES: usize = 32;
const CODE_LASTS: Duration = Duration::from_secs(120);
const CODED_LASTS: Duration = Duration::from_secs(12 * 3600);
const MOST: usize = 1_000;
const SIGNING: usize = 4;

struct Code {
    principal: Principal,
    until: Instant,
}

pub(crate) struct Grant {
    pub(crate) entry: Entry,
    pub(crate) challenge: String,
    pub(crate) until: Instant,
}

#[derive(Default)]
pub(crate) struct Held {
    codes: HashMap<String, Code>,
    pub(crate) grants: HashMap<String, Grant>,
    pub(crate) promises: HashMap<String, Promise>,
    pub(crate) entries: Entries,
}

pub type Standing = Arc<dyn Fn(&Principal) -> bool + Send + Sync>;

#[derive(Clone)]
pub struct Door {
    identity: Arc<dyn Identity>,
    standing: Standing,
    held: Arc<Mutex<Held>>,
    signing: Arc<(AtomicUsize, Mutex<()>)>,
    pub(crate) passkeys: Option<Arc<dyn Passkeys>>,
    pub(crate) questions: Arc<Questions>,
}

pub fn token() -> Result<String, String> {
    let mut read = [0u8; BYTES];
    File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut read))
        .map_err(|error| format!("cannot read random bytes: {error}"))?;
    Ok(read.iter().map(|byte| format!("{byte:02x}")).collect())
}

impl Door {
    pub fn new(identity: Arc<dyn Identity>) -> Door {
        Door {
            identity,
            standing: Arc::new(|_| true),
            held: Arc::default(),
            signing: Arc::default(),
            passkeys: None,
            questions: Arc::default(),
        }
    }

    pub fn standing(self, standing: Standing) -> Door {
        Door { standing, ..self }
    }

    pub fn passkeys(self, passkeys: Arc<dyn Passkeys>) -> Door {
        Door {
            passkeys: Some(passkeys),
            ..self
        }
    }

    pub fn remembering(self, ledger: Arc<dyn Ledger>) -> Door {
        self.held().entries = Entries::kept_in(ledger);
        self
    }

    pub(crate) fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn code(&self, principal: Principal) -> Result<String, String> {
        let now = Instant::now();
        let mut held = self.held();
        held.codes.retain(|_, each| each.until > now);
        if held.codes.len() >= MOST {
            return Err("too many people are entering at once; try again in a minute".to_string());
        }
        let (code, until) = (token()?, now + CODE_LASTS);
        held.codes.insert(code.clone(), Code { principal, until });
        Ok(code)
    }

    pub(crate) fn promised(&self, grant: Grant) -> Result<String, String> {
        let now = Instant::now();
        let mut held = self.held();
        held.grants.retain(|_, each| each.until > now);
        if held.grants.len() >= MOST {
            return Err("too many people are entering at once; try again in a minute".to_string());
        }
        let code = token()?;
        held.grants.insert(code.clone(), grant);
        Ok(code)
    }

    fn coded(&self, credential: &str) -> Option<Result<String, String>> {
        let mut held = self.held();
        let found = held.codes.get(credential)?;
        if found.until <= Instant::now() {
            held.codes.remove(credential);
            return None;
        }
        let principal = found.principal.clone();
        let until = now() + CODED_LASTS.as_secs();
        let entry = held.entries.put(Entry::ending(principal, None, until));
        if entry.is_ok() {
            held.codes.remove(credential);
        }
        Some(entry)
    }

    pub fn redeem(&self, code: &str) -> Result<Option<String>, String> {
        self.coded(code).transpose()
    }

    pub fn enter(&self, credential: &str) -> Result<Option<String>, String> {
        let known = self.identity.identify(credential);
        let Some((principal, mark)) = known.zip(self.identity.mark(credential)) else {
            return Ok(None);
        };
        let entry = Entry::renewing(principal, mark);
        self.held().entries.put(entry).map(Some)
    }

    pub(crate) fn in_turn<T>(&self, work: impl FnOnce() -> T) -> Result<T, String> {
        let (waiting, turn) = &*self.signing;
        if waiting.fetch_add(1, Ordering::SeqCst) >= SIGNING {
            waiting.fetch_sub(1, Ordering::SeqCst);
            return Err("too many people are entering at once; try again in a minute".to_string());
        }
        let done = {
            let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
            work()
        };
        waiting.fetch_sub(1, Ordering::SeqCst);
        Ok(done)
    }

    pub(crate) fn proves(&self, name: &str, password: &str) -> Result<bool, String> {
        self.in_turn(|| self.identity.signed(name, password).is_some())
    }

    pub fn known(&self, name: &str) -> Option<Principal> {
        self.identity.known(name)
    }

    pub fn sign_in(&self, name: &str, password: &str) -> Result<Option<String>, String> {
        let credential = self.in_turn(|| self.identity.signed(name, password))?;
        credential.map_or(Ok(None), |credential| self.enter(&credential))
    }

    pub fn admit(&self, admitted: Admitted) -> Result<String, String> {
        let until = now() + admitted.lasts.as_secs();
        let entry = Entry::ending(admitted.principal, None, until);
        self.held().entries.put(entry)
    }

    pub fn inside(&self, entry: &str) -> Option<Principal> {
        let found = self.held().entries.get(entry)?;
        match found.link {
            Some(_) => None,
            None => self.stands(entry, found),
        }
    }

    pub(crate) fn linked(&self, token: &str) -> Option<(Principal, Link)> {
        let found = self.held().entries.get(token)?;
        let link = found.link.clone().filter(|link| !link.renews)?;
        Some((self.stands(token, found)?, link))
    }

    pub(crate) fn stands(&self, entry: &str, found: Entry) -> Option<Principal> {
        let current = match &found.mark {
            Some(mark) => self.identity.marked(mark),
            None => Some(found.principal),
        };
        let current = current.filter(|person| (self.standing)(person));
        if current.is_none() {
            self.leave(entry);
            return None;
        }
        current
    }

    pub fn leave(&self, entry: &str) {
        self.held().entries.remove(entry);
    }

    pub fn left(&self, entry: &str) -> u32 {
        self.held().entries.left(entry)
    }

    pub fn stay(&self, entry: &str) -> bool {
        let inside = self.inside(entry).is_some();
        if inside {
            self.held().entries.renew(entry);
        }
        inside
    }

    pub fn alone(&self, entry: &str) -> Option<(Principal, usize)> {
        let person = self.inside(entry)?;
        let mut held = self.held();
        held.codes.retain(|_, each| each.principal.id != person.id);
        held.grants
            .retain(|_, each| each.entry.principal.id != person.id);
        held.promises
            .retain(|_, each| each.entry.principal.id != person.id);
        let ended = held.entries.alone(entry, &person.id);
        Some((person, ended))
    }
}

#[cfg(test)]
mod tests;
