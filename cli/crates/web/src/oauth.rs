use crate::door::{Door, token};
use crate::entries::{Entry, now};
use crate::links::{Link, STAYS, TERMINAL};
use encoding::base64::encode_url;
use encoding::sha256::sha256;
use std::time::{Duration, Instant};

mod approving;
mod clients;
mod describing;
mod exchanging;
mod form;

pub use clients::Documents;
pub(crate) use describing::{RESOURCE, takes};

const ACCESS: u64 = 3_600;
const LASTS: u64 = 90 * 24 * 3_600;
const CODE_LASTS: Duration = Duration::from_secs(60);
const MOST: usize = 1_000;

pub(crate) struct Promise {
    pub entry: Entry,
    pub link: Link,
    pub redirect: String,
    pub challenge: String,
    pub until: Instant,
}

pub(crate) struct Tokens {
    pub access: String,
    pub renewal: Option<String>,
    pub scopes: String,
    pub lasts: u64,
}

pub(crate) struct Proof<'a> {
    pub client: &'a str,
    pub redirect: &'a str,
    pub verifier: &'a str,
}

pub(crate) fn challenge(verifier: &str) -> String {
    encode_url(&sha256(verifier.as_bytes()))
        .trim_end_matches('=')
        .to_string()
}

fn proven(promise: &Promise, proof: &Proof) -> bool {
    promise.until > Instant::now()
        && promise.link.client == proof.client
        && promise.redirect == proof.redirect
        && promise.challenge == challenge(proof.verifier)
}

impl Door {
    pub(crate) fn promise(
        &self,
        entry: &str,
        (link, redirect, challenge): (Link, String, String),
    ) -> Result<Option<String>, String> {
        if self.inside(entry).is_none() {
            return Ok(None);
        }
        let mut held = self.held();
        let Some(found) = held.entries.get(entry) else {
            return Ok(None);
        };
        let clock = Instant::now();
        held.promises.retain(|_, each| each.until > clock);
        if held.promises.len() >= MOST {
            return Err(
                "too many people are connecting at once; try again in a minute".to_string(),
            );
        }
        let until = match found.mark {
            Some(_) => now() + LASTS,
            None => found.until,
        };
        let code = token()?;
        let promise = Promise {
            entry: Entry::ending(found.principal, found.mark, until),
            link,
            redirect,
            challenge,
            until: clock + CODE_LASTS,
        };
        held.promises.insert(code.clone(), promise);
        Ok(Some(code))
    }

    fn issued(&self, entry: Entry, link: Link) -> Result<Tokens, String> {
        if link.scopes == [TERMINAL] {
            let lasts = entry.until.saturating_sub(now());
            return Ok(Tokens {
                access: self.held().entries.put(entry)?,
                renewal: None,
                scopes: TERMINAL.to_string(),
                lasts,
            });
        }
        let access = Entry {
            until: entry.until.min(now() + ACCESS),
            ..entry.clone()
        };
        let mut scopes = link.scopes.clone();
        scopes.push(STAYS.to_string());
        let (short, long) = (
            Link {
                renews: false,
                ..link.clone()
            },
            Link {
                renews: true,
                ..link
            },
        );
        let mut held = self.held();
        Ok(Tokens {
            access: held.entries.put(access.linked(short))?,
            renewal: Some(held.entries.put(entry.linked(long))?),
            scopes: scopes.join(" "),
            lasts: ACCESS,
        })
    }

    pub(crate) fn exchanged(&self, code: &str, proof: &Proof) -> Result<Option<Tokens>, String> {
        let found = self.held().promises.remove(code);
        let Some(promise) = found.filter(|promise| proven(promise, proof)) else {
            return Ok(None);
        };
        self.issued(promise.entry, promise.link).map(Some)
    }

    pub(crate) fn renewed(&self, renewal: &str, client: &str) -> Result<Option<Tokens>, String> {
        let found = self.held().entries.get(renewal);
        let Some(entry) = found else {
            return Ok(None);
        };
        let link = entry.link.clone();
        let Some(link) = link.filter(|link| link.renews && link.client == client) else {
            return Ok(None);
        };
        if self.stands(renewal, entry.clone()).is_none() {
            return Ok(None);
        }
        if !self.held().entries.remove(renewal) {
            return Ok(None);
        }
        let entry = Entry {
            link: None,
            ..entry
        };
        self.issued(entry, link).map(Some)
    }

    pub(crate) fn revoked(&self, token: &str) {
        let mut held = self.held();
        let found = held.entries.get(token);
        if let Some((link, person)) = found.and_then(|each| Some((each.link?, each.principal))) {
            held.entries.unlink(&person.id, &link.id);
        }
    }
}

#[cfg(test)]
mod tests;
