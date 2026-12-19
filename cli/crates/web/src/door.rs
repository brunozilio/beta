use access::{Admitted, Identity, Principal};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const BYTES: usize = 32;
const CODE_LASTS: Duration = Duration::from_secs(120);
const ENTRY_LASTS: Duration = Duration::from_secs(12 * 3600);
const PASS_LASTS: Duration = Duration::from_secs(30);
const MOST: usize = 1_000;
const SIGNING: usize = 4;

#[derive(Clone)]
pub struct Entered {
    pub principal: Principal,
    key: Option<String>,
    until: Instant,
}

#[derive(Default)]
struct Held {
    codes: HashMap<String, Entered>,
    entries: HashMap<String, Entered>,
    passes: HashMap<String, Entered>,
}

pub type Standing = Arc<dyn Fn(&Principal) -> bool + Send + Sync>;

#[derive(Clone)]
pub struct Door {
    identity: Arc<dyn Identity>,
    standing: Standing,
    held: Arc<Mutex<Held>>,
    signing: Arc<(AtomicUsize, Mutex<()>)>,
}

pub fn token() -> Result<String, String> {
    let mut read = [0u8; BYTES];
    File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut read))
        .map_err(|error| format!("cannot read random bytes: {error}"))?;
    Ok(read.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn put(list: &mut HashMap<String, Entered>, entered: Entered) -> Result<String, String> {
    let now = Instant::now();
    list.retain(|_, each| each.until > now);
    if list.len() >= MOST {
        return Err("too many people are entering at once; try again in a minute".to_string());
    }
    let token = token()?;
    list.insert(token.clone(), entered);
    Ok(token)
}

impl Door {
    pub fn new(identity: Arc<dyn Identity>) -> Door {
        Door {
            identity,
            standing: Arc::new(|_| true),
            held: Arc::default(),
            signing: Arc::default(),
        }
    }

    pub fn standing(self, standing: Standing) -> Door {
        Door { standing, ..self }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn code(&self, principal: Principal) -> Result<String, String> {
        let entered = Entered {
            principal,
            key: None,
            until: Instant::now() + CODE_LASTS,
        };
        put(&mut self.held().codes, entered)
    }

    pub fn enter(&self, credential: &str) -> Result<Option<String>, String> {
        let now = Instant::now();
        let coded = self.held().codes.remove(credential);
        let coded = coded.filter(|each| each.until > now);
        let known = || {
            let principal = self.identity.identify(credential)?;
            Some((principal, Some(credential.to_string())))
        };
        let found = match coded {
            Some(entered) => Some((entered.principal, None)),
            None => known(),
        };
        let Some((principal, key)) = found else {
            return Ok(None);
        };
        let entered = Entered {
            principal,
            key,
            until: now + ENTRY_LASTS,
        };
        put(&mut self.held().entries, entered).map(Some)
    }

    pub fn sign_in(&self, name: &str, password: &str) -> Result<Option<String>, String> {
        let (waiting, turn) = &*self.signing;
        if waiting.fetch_add(1, Ordering::SeqCst) >= SIGNING {
            waiting.fetch_sub(1, Ordering::SeqCst);
            return Err("too many people are entering at once; try again in a minute".to_string());
        }
        let credential = {
            let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
            self.identity.signed(name, password)
        };
        waiting.fetch_sub(1, Ordering::SeqCst);
        credential.map_or(Ok(None), |credential| self.enter(&credential))
    }

    pub fn admit(&self, admitted: Admitted) -> Result<String, String> {
        let entered = Entered {
            principal: admitted.principal,
            key: None,
            until: Instant::now() + admitted.lasts,
        };
        put(&mut self.held().entries, entered)
    }

    pub fn inside(&self, entry: &str) -> Option<Principal> {
        let found = self.held().entries.get(entry).cloned()?;
        let current = match &found.key {
            Some(key) => self.identity.identify(key),
            None => Some(found.principal.clone()),
        };
        let current = current.filter(|person| (self.standing)(person));
        if current.is_none() || found.until <= Instant::now() {
            self.leave(entry);
            return None;
        }
        current
    }

    pub fn leave(&self, entry: &str) {
        self.held().entries.remove(entry);
    }

    pub fn pass(&self, principal: Principal) -> Result<String, String> {
        let entered = Entered {
            principal,
            key: None,
            until: Instant::now() + PASS_LASTS,
        };
        put(&mut self.held().passes, entered)
    }
}

impl Identity for Door {
    fn identify(&self, credential: &str) -> Option<Principal> {
        let passed = self.held().passes.remove(credential);
        match passed.filter(|each| each.until > Instant::now()) {
            Some(entered) => Some(entered.principal),
            None => self.identity.identify(credential),
        }
    }
}

#[cfg(test)]
mod tests;
