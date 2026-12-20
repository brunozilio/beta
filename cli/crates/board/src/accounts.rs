use crate::machine::Programs;
use crate::value::{list, object};
use json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const LIFE: Duration = Duration::from_secs(60);

type Kept = Option<(Instant, String, Value)>;

pub struct Accounts {
    program: PathBuf,
    programs: Programs,
    cached: Mutex<Kept>,
}

impl Accounts {
    pub fn new(program: &Path, programs: Programs) -> Accounts {
        Accounts {
            program: program.to_path_buf(),
            programs,
            cached: Mutex::new(None),
        }
    }

    pub fn read(&self, home: &Path, language: &str) -> Result<Value, String> {
        let mut cached = self.cached.lock().unwrap_or_else(PoisonError::into_inner);
        let young = cached
            .as_ref()
            .filter(|(at, said, _)| at.elapsed() < LIFE && said == language);
        if let Some((_, _, found)) = young {
            return Ok(found.clone());
        }
        let found = self.asked(home, language)?;
        *cached = Some((Instant::now(), language.to_string(), found.clone()));
        Ok(found)
    }

    fn asked(&self, home: &Path, language: &str) -> Result<Value, String> {
        let program = self.program.to_string_lossy();
        let ran = self.programs.run(&[&program, "accounts", language], home);
        let told = json::parse(ran.out.trim()).ok().filter(|_| ran.ok);
        let Some(told) = told else {
            return Err(format!("cannot read the accounts: {}", ran.err.trim()));
        };
        let accounts = Value::Array(list(&told, "accounts").to_vec());
        Ok(object(vec![("accounts", accounts)]))
    }
}

#[cfg(test)]
mod tests;
