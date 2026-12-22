use crate::machine::Programs;
use crate::value::{list, object, text};
use json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const LIFE: Duration = Duration::from_secs(60);
const TERMINAL_ONLY: &str = "local";

type Whose = (String, String, bool);

pub struct Accounts {
    program: PathBuf,
    programs: Programs,
    cached: Mutex<HashMap<Whose, (Instant, Value)>>,
}

impl Accounts {
    pub fn new(program: &Path, programs: Programs) -> Accounts {
        Accounts {
            program: program.to_path_buf(),
            programs,
            cached: Mutex::default(),
        }
    }

    fn cached(&self) -> MutexGuard<'_, HashMap<Whose, (Instant, Value)>> {
        self.cached.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn forget(&self, person: &str) {
        self.cached().retain(|(whose, ..), _| whose != person);
    }

    pub fn forget_all(&self) {
        self.cached().clear();
    }

    pub fn read(
        &self,
        home: &Path,
        (language, listed): (&str, bool),
        person: Option<(&str, &str)>,
    ) -> Result<Value, String> {
        let whose = person.map_or("", |(id, _)| id).to_string();
        let key = (whose, language.to_string(), listed);
        let young = |(at, found): &(Instant, Value)| (at.elapsed() < LIFE).then(|| found.clone());
        if let Some(found) = self.cached().get(&key).and_then(young) {
            return Ok(found);
        }
        let lent = person.map(|(_, lent)| lent);
        let found = self.asked(home, (language, listed), lent)?;
        self.cached().insert(key, (Instant::now(), found.clone()));
        Ok(found)
    }

    fn asked(
        &self,
        home: &Path,
        (language, listed): (&str, bool),
        lent: Option<&str>,
    ) -> Result<Value, String> {
        let program = self.program.to_string_lossy();
        let mut line = vec![&*program, "accounts", language];
        line.extend(listed.then_some("listed"));
        let variable = variable();
        let extra = lent.map(|lent| (variable.as_str(), lent));
        let ran = self
            .programs
            .run_with(&line, home, (None, extra.as_slice()));
        let told = json::parse(ran.out.trim()).ok().filter(|_| ran.ok);
        let Some(told) = told else {
            return Err(format!("cannot read the accounts: {}", ran.err.trim()));
        };
        let listed = |name: &str| Value::Array(list(&told, name).to_vec());
        let offered = list(&told, "accounts").iter();
        let offered = offered.filter(|each| text(each, "id") != TERMINAL_ONLY);
        Ok(object(vec![
            ("accounts", Value::Array(offered.cloned().collect())),
            ("tools", listed("tools")),
            ("catalog", listed("catalog")),
        ]))
    }
}

pub fn variable() -> String {
    sys::brand::variable("PERSON")
}

#[cfg(test)]
mod tests;
