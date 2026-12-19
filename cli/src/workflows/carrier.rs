use super::ledger::Ledger;
use crate::store::lock::locked;

const CARRIER: &str = "carrier";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claimed {
    Taken,
    Held(String),
}

pub struct Carrier<'a> {
    pub id: &'a str,
    pub beat_ms: i64,
}

fn held(text: &str) -> (String, i64) {
    let mut words = text.split_whitespace();
    let id = words.next().unwrap_or_default().to_string();
    let beat = words.next().and_then(|beat| beat.parse().ok());
    (id, beat.unwrap_or(0))
}

impl Ledger<'_> {
    pub fn claim(
        &self,
        run: &str,
        carrier: &Carrier,
        alive: &dyn Fn(&str, i64) -> bool,
    ) -> Result<Claimed, String> {
        let path = self.path(run, CARRIER)?;
        locked(self.files, &path, || {
            let text = match self.files.exists(&path) {
                true => self.files.read(&path)?,
                false => String::new(),
            };
            let (id, beat) = held(&text);
            if !id.is_empty() && id != carrier.id && alive(&id, beat) {
                return Ok(Claimed::Held(id));
            }
            self.files
                .write(&path, &format!("{} {}", carrier.id, carrier.beat_ms))?;
            Ok(Claimed::Taken)
        })
    }

    pub fn release(&self, run: &str, carrier: &str) -> Result<(), String> {
        let path = self.path(run, CARRIER)?;
        locked(self.files, &path, || {
            let text = self.files.read(&path).unwrap_or_default();
            match held(&text).0 == carrier {
                true => self.files.remove(&path),
                false => Ok(()),
            }
        })
    }
}

#[cfg(test)]
mod tests;
