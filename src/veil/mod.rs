mod forms;
mod handed;
mod hooked;
mod network;
mod outbound;
mod shown;
mod text;
mod written;

use crate::hooks::guardrails::sensitive::every;
use json::Value;
use sdk::ports::{Random, Vault};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

pub use hooked::hooks;

pub const SWITCH: &str = "hide_sensitive";
pub const OPEN: char = '⟦';
pub const CLOSE: char = '⟧';
const KEPT: &str = "veil";
const REMEMBERED: usize = 4_096;
const CODE_BYTES: usize = 8;
const SECRET: &str = "secret";
const DEEP: usize = 64;
const DEEP_PERSONAL: usize = 16;

pub struct Veil {
    key: Vec<u8>,
    on: AtomicBool,
    table: Mutex<Vec<(String, String)>>,
    deep: AtomicUsize,
    seen: Mutex<HashMap<(u64, usize), String>>,
    written: written::Written,
    handed: handed::Handed,
}

impl Veil {
    pub fn new(key: &str, config: &Value) -> Veil {
        let veil = Veil {
            key: key.as_bytes().to_vec(),
            on: AtomicBool::new(true),
            table: Mutex::new(Vec::new()),
            deep: AtomicUsize::new(0),
            seen: Mutex::new(HashMap::new()),
            written: written::Written::default(),
            handed: handed::Handed::default(),
        };
        veil.configure(config);
        veil
    }

    fn table(&self) -> MutexGuard<'_, Vec<(String, String)>> {
        self.table.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn seen(&self) -> MutexGuard<'_, HashMap<(u64, usize), String>> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    fn remembered(&self) -> usize {
        self.seen().len()
    }

    fn scanned(&self, text: &str) -> String {
        let mut table = self.table();
        for (kind, value) in every(text) {
            if table.iter().any(|(known, _)| *known == value) {
                continue;
            }
            let deeper = self.deep(kind).then(|| forms::deeper(&value));
            for form in forms::forms(&value)
                .into_iter()
                .chain(deeper.unwrap_or_default())
            {
                if !table.iter().any(|(known, _)| *known == form) {
                    let code = self.code(kind, &form);
                    table.push((form, code));
                }
            }
            let code = self.code(kind, &value);
            table.push((value, code));
            table.sort_by_key(|(known, _)| std::cmp::Reverse(known.len()));
        }
        table
            .iter()
            .filter(|(value, _)| text.contains(value.as_str()))
            .fold(text.to_string(), |hidden, (value, code)| {
                hidden.replace(value.as_str(), code)
            })
    }

    fn deep(&self, kind: &str) -> bool {
        let most = if kind == SECRET { DEEP } else { DEEP_PERSONAL };
        let taken = |used: usize| (used < most).then_some(used + 1);
        let took = self
            .deep
            .try_update(Ordering::SeqCst, Ordering::SeqCst, taken);
        took.is_ok()
    }

    fn code(&self, kind: &str, value: &str) -> String {
        let digest = encoding::hmac::hmac_sha256(&self.key, value.as_bytes());
        let hex: String = digest[..CODE_BYTES]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        format!("{OPEN}{kind}:{hex}{CLOSE}")
    }
}

pub fn key(vault: &dyn Vault, random: &dyn Random) -> Result<String, String> {
    if let Some(Value::String(key)) = vault.get(KEPT)? {
        return Ok(key);
    }
    let key = random.token(64);
    vault.put(KEPT, Some(&Value::String(key.clone())))?;
    Ok(key)
}

fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub fn switched_on(config: &Value) -> bool {
    !matches!(config.get(SWITCH), Some(Value::Bool(false)))
}

impl Veil {
    pub fn hide(&self, text: &str) -> String {
        if !self.on.load(Ordering::SeqCst) || text.is_empty() {
            return text.to_string();
        }
        let print = fingerprint(text);
        let known = self.table().len();
        if let Some(hidden) = self.seen().get(&(print, known)) {
            return hidden.clone();
        }
        let hidden = self.scanned(text);
        let key = (print, self.table().len());
        let mut seen = self.seen();
        if seen.len() >= REMEMBERED {
            seen.clear();
        }
        seen.insert(key, hidden.clone());
        hidden
    }

    pub fn reveal(&self, text: &str) -> String {
        if !text.contains(OPEN) {
            return text.to_string();
        }
        self.table()
            .iter()
            .fold(text.to_string(), |shown, (value, code)| {
                shown.replace(code.as_str(), value)
            })
    }

    pub fn held(&self, text: &str, personal: bool) -> Option<String> {
        if !self.on.load(Ordering::SeqCst) {
            return None;
        }
        let secret = format!("{OPEN}{SECRET}:");
        let table = self.table();
        let mut kept = table
            .iter()
            .filter(|(_, code)| personal || code.starts_with(&secret));
        let found = kept.find(|(value, code)| text.contains(value.as_str()) || text.contains(code));
        found.map(|(_, code)| code.clone())
    }

    pub fn written(&self) -> Option<&written::Written> {
        self.on.load(Ordering::SeqCst).then_some(&self.written)
    }

    pub fn handed(&self) -> Option<&handed::Handed> {
        self.on.load(Ordering::SeqCst).then_some(&self.handed)
    }

    pub fn forget(&self) {
        self.written.forget();
        self.handed.forget();
    }

    pub fn note(&self) -> Option<&str> {
        self.on.load(Ordering::SeqCst).then_some(text::NOTE)
    }

    pub fn configure(&self, config: &Value) {
        self.on.store(switched_on(config), Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests;
