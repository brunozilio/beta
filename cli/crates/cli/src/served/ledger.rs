use access::Ledger;
use json::Value;
use remote::{files, journal};
use std::path::PathBuf;

const KEPT: &str = "entries.json";

pub struct Signed {
    pub home: PathBuf,
}

impl Ledger for Signed {
    fn read(&self) -> Value {
        files::load(&self.home, KEPT)
    }

    fn write(&self, entries: &Value) {
        if let Err(problem) = files::store(&self.home, KEPT, entries) {
            journal::note(&self.home, &problem);
        }
    }
}
