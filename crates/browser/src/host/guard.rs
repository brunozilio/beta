use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};

use super::proof::{self, NONCE};

const KEPT: usize = 256;

pub struct Guard {
    key: [u8; 32],
    issued: Mutex<VecDeque<[u8; NONCE]>>,
}

pub struct Greeting {
    pub proof: String,
    pub nonce: [u8; NONCE],
}

impl Guard {
    pub fn new(key: &[u8]) -> Guard {
        Guard {
            key: proof::link_key(key),
            issued: Mutex::new(VecDeque::new()),
        }
    }

    fn issued(&self) -> MutexGuard<'_, VecDeque<[u8; NONCE]>> {
        self.issued
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn greet(&self, theirs: &[u8; NONCE]) -> Result<Greeting, String> {
        let nonce = proof::nonce()?;
        let mut issued = self.issued();
        if issued.len() == KEPT {
            issued.pop_front();
        }
        issued.push_back(nonce);
        Ok(Greeting {
            proof: proof::signed(&self.key, "hub", &[theirs, &nonce]),
            nonce,
        })
    }

    pub fn admit(&self, nonce: &str, shown: &str, body: &[u8]) -> Option<[u8; NONCE]> {
        let nonce = proof::nonce_of(nonce)?;
        let expected = proof::signed(&self.key, "client", &[&nonce, body]);
        if !proof::same(shown.as_bytes(), expected.as_bytes()) {
            return None;
        }
        let mut issued = self.issued();
        let at = issued.iter().position(|known| *known == nonce)?;
        issued.remove(at);
        Some(nonce)
    }

    pub fn sign(&self, nonce: &[u8; NONCE], answer: &[u8]) -> String {
        proof::signed(&self.key, "answer", &[nonce, answer])
    }
}

#[cfg(test)]
mod tests;
