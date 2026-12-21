use crate::door::token;
use access::{Ledger, Principal, Role};
use encoding::sha256::sha256_hex;
use json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const MOST: usize = 1_000;
const EACH: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub principal: Principal,
    pub mark: Option<String>,
    pub until: u64,
}

#[derive(Default)]
pub(crate) struct Entries {
    held: HashMap<String, Entry>,
    made: HashMap<String, u64>,
    next: u64,
    ledger: Option<Arc<dyn Ledger>>,
}

pub(crate) fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}

fn text(value: &Value, name: &str) -> Option<String> {
    Some(value.get(name)?.as_str()?.to_string())
}

fn read(value: &Value) -> Option<(String, Entry)> {
    let entry = Entry {
        principal: Principal {
            id: text(value, "id")?,
            name: text(value, "name")?,
            role: Role::named(&text(value, "role")?)?,
        },
        mark: text(value, "mark"),
        until: value.get("until")?.as_f64()? as u64,
    };
    Some((text(value, "entry")?, entry))
}

fn written((digest, entry): (&String, &Entry)) -> Value {
    let text = |text: &str| Value::String(text.to_string());
    let mut fields = vec![
        ("entry", text(digest)),
        ("id", text(&entry.principal.id)),
        ("name", text(&entry.principal.name)),
        ("role", text(entry.principal.role.name())),
        ("until", Value::Number(entry.until as f64)),
    ];
    if let Some(mark) = &entry.mark {
        fields.push(("mark", text(mark)));
    }
    let each = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(each).collect())
}

impl Entries {
    pub fn kept_in(ledger: Arc<dyn Ledger>) -> Entries {
        let kept = ledger.read();
        let mut held: HashMap<String, Entry> = kept
            .as_array()
            .unwrap_or_default()
            .iter()
            .filter_map(read)
            .collect();
        let now = now();
        held.retain(|_, entry| entry.until > now);
        Entries {
            held,
            ledger: Some(ledger),
            ..Entries::default()
        }
    }

    fn keep(&self) {
        if let Some(ledger) = &self.ledger {
            ledger.write(&Value::Array(self.held.iter().map(written).collect()));
        }
    }

    fn make_room_for(&mut self, principal: &Principal) {
        let theirs = self
            .held
            .iter()
            .filter(|(_, each)| each.principal.id == principal.id);
        let made = |key: &String| self.made.get(key).copied().unwrap_or(0);
        let mut theirs: Vec<(u64, u64, String)> = theirs
            .map(|(key, each)| (made(key), each.until, key.clone()))
            .collect();
        theirs.sort();
        let over = (theirs.len() + 1).saturating_sub(EACH);
        for (_, _, key) in theirs.into_iter().take(over) {
            self.held.remove(&key);
        }
    }

    pub fn put(&mut self, entry: Entry) -> Result<String, String> {
        let now = now();
        self.held.retain(|_, each| each.until > now);
        self.make_room_for(&entry.principal);
        if self.held.len() >= MOST {
            return Err("too many people are entering at once; try again in a minute".to_string());
        }
        let token = token()?;
        let key = sha256_hex(token.as_bytes());
        self.next += 1;
        self.held.insert(key.clone(), entry);
        self.made.insert(key, self.next);
        self.made.retain(|key, _| self.held.contains_key(key));
        self.keep();
        Ok(token)
    }

    pub fn get(&self, token: &str) -> Option<Entry> {
        self.held.get(&sha256_hex(token.as_bytes())).cloned()
    }

    pub fn remove(&mut self, token: &str) {
        if self.held.remove(&sha256_hex(token.as_bytes())).is_some() {
            self.keep();
        }
    }
}
