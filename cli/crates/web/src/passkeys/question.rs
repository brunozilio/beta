use crate::door::token;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub const LASTS: Duration = Duration::from_secs(300);
const MOST: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Purpose {
    Enter,
    Add(String),
}

struct Question {
    token: String,
    challenge: Vec<u8>,
    purpose: Purpose,
    until: Instant,
}

#[derive(Default)]
pub struct Questions {
    asked: Mutex<Vec<Question>>,
}

fn challenge() -> Result<Vec<u8>, String> {
    if cfg!(test) {
        return Ok(vec![7; 32]);
    }
    let digits = token()?.into_bytes();
    let digit = |byte: u8| char::from(byte).to_digit(16).unwrap_or(0) as u8;
    let pairs = digits
        .chunks(2)
        .map(|two| digit(two[0]) << 4 | digit(two[1]));
    Ok(pairs.collect())
}

impl Questions {
    fn asked(&self) -> MutexGuard<'_, Vec<Question>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn ask(&self, purpose: Purpose) -> Result<(String, Vec<u8>), String> {
        let (token, challenge) = (token()?, challenge()?);
        let now = Instant::now();
        let mut asked = self.asked();
        asked.retain(|each| each.until > now);
        if asked.len() >= MOST {
            asked.remove(0);
        }
        asked.push(Question {
            token: token.clone(),
            challenge: challenge.clone(),
            purpose,
            until: now + LASTS,
        });
        Ok((token, challenge))
    }

    pub fn take(&self, token: &str, purpose: &Purpose) -> Option<Vec<u8>> {
        let mut asked = self.asked();
        let at = asked.iter().position(|each| each.token == token)?;
        let found = asked.remove(at);
        let right = found.until > Instant::now() && found.purpose == *purpose;
        right.then_some(found.challenge)
    }
}

#[cfg(test)]
mod tests;
