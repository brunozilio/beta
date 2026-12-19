use crate::workflow::held;
use sdk::workflow::Tally;
use sdk::workflow::ports::Breakers;
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
pub struct MemoryBreakers {
    tallies: Mutex<BTreeMap<String, Tally>>,
}

impl MemoryBreakers {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tally(&self, key: &str) -> Tally {
        held(&self.tallies).get(key).copied().unwrap_or_default()
    }
}

impl Breakers for MemoryBreakers {
    fn get(&self, key: &str) -> Result<Tally, String> {
        Ok(self.tally(key))
    }

    fn put(&self, key: &str, tally: &Tally) -> Result<(), String> {
        held(&self.tallies).insert(key.to_string(), *tally);
        Ok(())
    }
}
