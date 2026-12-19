use crate::workflow::link::{Link, shape};
use sdk::workflow::fields::string;
use sdk::workflow::{Breakers, Tally};
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use wire::workflow::codec::{Wire, put};

#[derive(Default)]
pub(crate) struct MemoryBreakers {
    tallies: Mutex<BTreeMap<String, Tally>>,
}

impl Breakers for MemoryBreakers {
    fn get(&self, key: &str) -> Result<Tally, String> {
        let tallies = self.tallies.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(tallies.get(key).copied().unwrap_or_default())
    }

    fn put(&self, key: &str, tally: &Tally) -> Result<(), String> {
        let mut tallies = self.tallies.lock().unwrap_or_else(PoisonError::into_inner);
        tallies.insert(key.to_string(), *tally);
        Ok(())
    }
}

pub(crate) struct RemoteBreakers {
    pub(crate) link: Link,
}

impl Breakers for RemoteBreakers {
    fn get(&self, key: &str) -> Result<Tally, String> {
        let tally = self.link.ask("breaker.get", vec![("key", string(key))])?;
        Tally::take(&tally).map_err(|error| shape("breaker.get", &error))
    }

    fn put(&self, key: &str, tally: &Tally) -> Result<(), String> {
        let params = vec![("key", string(key)), ("tally", put(tally))];
        self.link.ask("breaker.put", params).map(drop)
    }
}
