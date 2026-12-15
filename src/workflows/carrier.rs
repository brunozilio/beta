use super::ledger::Ledger;
use crate::store::lock::locked;

const CARRIER: &str = "carrier";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claimed {
    Taken,
    Held(String),
}

impl Ledger<'_> {
    pub fn claim(
        &self,
        run: &str,
        carrier: &str,
        alive: &dyn Fn(&str) -> bool,
    ) -> Result<Claimed, String> {
        let path = self.path(run, CARRIER)?;
        locked(self.files, &path, || {
            let held = match self.files.exists(&path) {
                true => self.files.read(&path)?.trim().to_string(),
                false => String::new(),
            };
            if !held.is_empty() && held != carrier && alive(&held) {
                return Ok(Claimed::Held(held));
            }
            self.files.write(&path, carrier)?;
            Ok(Claimed::Taken)
        })
    }

    pub fn release(&self, run: &str, carrier: &str) -> Result<(), String> {
        let path = self.path(run, CARRIER)?;
        locked(self.files, &path, || {
            let held = self.files.read(&path).unwrap_or_default();
            match held.trim() == carrier {
                true => self.files.remove(&path),
                false => Ok(()),
            }
        })
    }
}

#[cfg(test)]
mod tests;
