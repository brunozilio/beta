use crate::answer::{Expected, Person};
use crate::asking::Places;
use crate::provider::Provider;
use crate::settings::Settings;
use crate::signature::{self, Refused};
use crate::xml;
use access::{Admitted, Begun, SignOn};
use encoding::base64;
use sdk::ports::{Clock, Files, Http, Random};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const LASTS_MS: i64 = 10 * 60_000;
const FRESH_MS: i64 = 3_600_000;
const AGAIN_MS: i64 = 60_000;
const MOST: usize = 1_000;
const TOKEN: usize = 43;
const LARGEST: usize = 512 * 1024;
const LONGEST: usize = 400;
const LATE: &str = "this sign-in took too long or was already used; start again";
const PLAIN: &str =
    "the company's answer was refused; whoever runs this server finds the reason in its log";
const AWAY: &str = "the company's sign-in cannot be reached now; whoever runs this server finds the reason in its log";

struct Waiting {
    request: String,
    until: i64,
}

struct Known {
    provider: Arc<Provider>,
    read: i64,
    tried: i64,
}

pub struct Ports {
    pub http: Arc<dyn Http>,
    pub files: Arc<dyn Files>,
    pub clock: Arc<dyn Clock>,
    pub random: Arc<dyn Random>,
    pub noted: Arc<dyn Fn(&str) + Send + Sync>,
}

pub struct Saml {
    settings: Settings,
    entity: String,
    back: String,
    ports: Ports,
    waiting: Mutex<HashMap<String, Waiting>>,
    used: Mutex<HashMap<String, i64>>,
    known: Mutex<Option<Known>>,
}

fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Saml {
    pub fn new(settings: Settings, (entity, back): (String, String), ports: Ports) -> Saml {
        Saml {
            entity: settings.entity.clone().unwrap_or(entity),
            settings,
            back,
            ports,
            waiting: Mutex::default(),
            used: Mutex::default(),
            known: Mutex::default(),
        }
    }

    fn places(&self) -> Places<'_> {
        Places {
            entity: &self.entity,
            back: &self.back,
        }
    }

    fn read(&self, now: i64) -> Result<Provider, String> {
        let place = &self.settings.metadata;
        let text = match place.starts_with('/') {
            true => self.ports.files.read(place),
            false => self.ports.http.get(place, &[]).and_then(|reply| {
                let right = reply.status == 200;
                right
                    .then_some(reply.body)
                    .ok_or_else(|| format!("it answered {}", reply.status))
            }),
        };
        text.and_then(|text| Provider::read(&text, now))
            .map_err(|why| format!("cannot use the metadata in {place}: {why}"))
    }

    fn provider(&self, oldest: i64) -> Result<Arc<Provider>, String> {
        let now = self.ports.clock.now_ms();
        let mut known = held(&self.known);
        if let Some(known) = known.as_ref() {
            let recent = now - known.read < oldest || now - known.tried < AGAIN_MS;
            if recent {
                return Ok(Arc::clone(&known.provider));
            }
        }
        match (self.read(now), known.as_mut()) {
            (Ok(provider), _) => {
                let provider = Arc::new(provider);
                *known = Some(Known {
                    provider: Arc::clone(&provider),
                    read: now,
                    tried: now,
                });
                Ok(provider)
            }
            (Err(why), Some(known)) => {
                (self.ports.noted)(&format!("{why}; using the one read before"));
                known.tried = now;
                Ok(Arc::clone(&known.provider))
            }
            (Err(why), None) => {
                (self.ports.noted)(&why);
                Err(AWAY.to_string())
            }
        }
    }

    fn expected<'a>(&'a self, provider: &'a Provider, request: &'a str) -> Expected<'a> {
        Expected {
            provider: &provider.entity,
            audience: &self.entity,
            address: &self.back,
            request,
            groups: self.settings.groups.as_deref(),
            now: self.ports.clock.now_ms(),
        }
    }

    fn judged(&self, answer: &str, request: &str) -> Result<Person, String> {
        let text: String = answer.split_whitespace().collect();
        let text = String::from_utf8(base64::decode(&text)?).map_err(|_| "it is not UTF-8")?;
        let root = xml::read(&text, LARGEST)?;
        let mut provider = self.provider(FRESH_MS)?;
        self.expected(&provider, request).response(&root)?;
        let mut found = signature::assertion(&root, &provider.keys);
        if found == Err(Refused::Key) {
            provider = self.provider(AGAIN_MS)?;
            found = signature::assertion(&root, &provider.keys);
        }
        let assertion = found.map_err(|refused| match refused {
            Refused::Key => "no certificate in the metadata made its signature".to_string(),
            Refused::Why(why) => why,
        })?;
        let expected = self.expected(&provider, request);
        expected.response(&root)?;
        let person = expected.person(assertion)?;
        self.first(&person, expected.now)?;
        Ok(person)
    }

    fn first(&self, person: &Person, now: i64) -> Result<(), String> {
        let mut used = held(&self.used);
        used.retain(|_, until| *until > now);
        if used.contains_key(&person.assertion) {
            return Err("it was already used".to_string());
        }
        used.insert(person.assertion.clone(), person.until);
        Ok(())
    }
}

impl SignOn for Saml {
    fn begin(&self) -> Result<Begun, String> {
        let provider = self.provider(FRESH_MS)?;
        let state = self.ports.random.token(TOKEN);
        let request = format!("_{}", self.ports.random.token(TOKEN));
        let now = self.ports.clock.now_ms();
        let mut list = held(&self.waiting);
        list.retain(|_, each| each.until > now);
        let oldest = list.iter().min_by_key(|(_, each)| each.until);
        if let Some((state, _)) = oldest.filter(|_| list.len() >= MOST) {
            let state = state.clone();
            list.remove(&state);
        }
        let url = self
            .places()
            .asked(&provider.address, (&request, &state), now);
        let until = now + LASTS_MS;
        list.insert(state.clone(), Waiting { request, until });
        Ok(Begun { url, state })
    }

    fn finish(&self, state: &str, answer: &str) -> Result<Admitted, String> {
        let now = self.ports.clock.now_ms();
        let waiting = held(&self.waiting).remove(state);
        let waiting = waiting.filter(|each| each.until > now).ok_or(LATE)?;
        let person = self.judged(answer, &waiting.request).map_err(|why| {
            let why: String = why.chars().take(LONGEST).collect();
            (self.ports.noted)(&format!("a SAML sign-in was refused: {why}"));
            PLAIN.to_string()
        })?;
        let grants = &self.settings.grants;
        let mut admitted = grants.admitted(&person.id, person.name, &person.groups)?;
        if let Some(end) = person.session {
            let left = Duration::from_millis((end - now).max(0).unsigned_abs());
            admitted.lasts = admitted.lasts.min(left);
        }
        Ok(admitted)
    }

    fn posted(&self) -> bool {
        true
    }

    fn metadata(&self) -> Option<String> {
        Some(self.places().metadata())
    }
}

#[cfg(test)]
mod tests;
