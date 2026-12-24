use crate::door::token;
use crate::links::Link;
use access::{Ledger, Principal, Role};
use encoding::sha256::sha256_hex;
use json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const KEY: &str = "key";
const MOST: usize = 1_000;
const EACH: usize = 10;
const LINKED: usize = 40;
const HOUR: u64 = 3_600;
const UNUSED: u64 = 14 * 24 * HOUR;
const WHOLE: u64 = 90 * 24 * HOUR;
const SELDOM: u64 = HOUR;
const BEFORE: u64 = 12 * HOUR;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub principal: Principal,
    pub mark: Option<String>,
    pub until: u64,
    pub made: u64,
    pub renews: bool,
    pub link: Option<Link>,
}

impl Entry {
    pub fn renewing(principal: Principal, mark: String) -> Entry {
        let made = now();
        Entry {
            principal,
            mark: Some(mark),
            until: made + UNUSED,
            made,
            renews: true,
            link: None,
        }
    }

    pub fn ending(principal: Principal, mark: Option<String>, until: u64) -> Entry {
        Entry {
            principal,
            mark,
            until,
            made: now(),
            renews: false,
            link: None,
        }
    }

    pub fn linked(self, link: Link) -> Entry {
        Entry {
            link: Some(link),
            ..self
        }
    }

    fn used(&self) -> u64 {
        match self.renews {
            true => self.until.saturating_sub(UNUSED).max(self.made),
            false => self.made,
        }
    }

    fn renewed(&self, now: u64) -> Option<u64> {
        let until = (now + UNUSED).min(self.made + WHOLE);
        (self.renews && until >= self.until + SELDOM).then_some(until)
    }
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

#[derive(PartialEq, Eq, Clone, Copy)]
enum Kind {
    Person,
    App,
    Key,
}

fn kind(entry: &Entry) -> Kind {
    match &entry.link {
        None => Kind::Person,
        Some(link) if link.client == KEY => Kind::Key,
        Some(_) => Kind::App,
    }
}

fn text(value: &Value, name: &str) -> Option<String> {
    Some(value.get(name)?.as_str()?.to_string())
}

fn read(value: &Value, now: u64) -> Option<(String, Entry)> {
    let mark = text(value, "mark");
    let until = value.get("until")?.as_f64()? as u64;
    let made = value.get("made").and_then(Value::as_f64);
    let (made, renews) = match made {
        Some(made) => (made as u64, value.get("renews") == Some(&Value::Bool(true))),
        None if mark.is_some() && until <= now + BEFORE => (now, true),
        None => (until.saturating_sub(WHOLE), false),
    };
    let entry = Entry {
        principal: Principal {
            id: text(value, "id")?,
            name: text(value, "name")?,
            role: Role::named(&text(value, "role")?)?,
        },
        mark,
        until,
        made: made.min(now),
        renews,
        link: value.get("link").map(Link::read).unwrap_or_default(),
    };
    if value.get("link").is_some() && entry.link.is_none() {
        return None;
    }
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
        ("made", Value::Number(entry.made as f64)),
        ("renews", Value::Bool(entry.renews)),
    ];
    if let Some(mark) = &entry.mark {
        fields.push(("mark", text(mark)));
    }
    if let Some(link) = &entry.link {
        fields.push(("link", link.value()));
    }
    let each = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(each).collect())
}

impl Entries {
    pub fn kept_in(ledger: Arc<dyn Ledger>) -> Entries {
        let kept = ledger.read();
        let now = now();
        let mut held: HashMap<String, Entry> = kept
            .as_array()
            .unwrap_or_default()
            .iter()
            .filter_map(|each| read(each, now))
            .collect();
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

    fn make_room_for(&mut self, entry: &Entry) {
        let kind = kind(entry);
        let most = if kind == Kind::Person { EACH } else { LINKED };
        let theirs = self.held.iter().filter(|(_, each)| {
            each.principal.id == entry.principal.id && kind == self::kind(each)
        });
        let made = |key: &String| self.made.get(key).copied().unwrap_or(0);
        let mut theirs: Vec<(u64, u64, String)> = theirs
            .map(|(key, each)| (each.used(), made(key), key.clone()))
            .collect();
        theirs.sort();
        let over = (theirs.len() + 1).saturating_sub(most);
        for (_, _, key) in theirs.into_iter().take(over) {
            self.held.remove(&key);
        }
    }

    pub fn put(&mut self, entry: Entry) -> Result<String, String> {
        let now = now();
        self.held.retain(|_, each| each.until > now);
        self.make_room_for(&entry);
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

    pub fn get(&mut self, token: &str) -> Option<Entry> {
        let key = sha256_hex(token.as_bytes());
        let found = self.held.get(&key)?.clone();
        if found.until > now() {
            return Some(found);
        }
        self.held.remove(&key);
        self.keep();
        None
    }

    pub fn left(&mut self, token: &str) -> u32 {
        let until = self.get(token).map_or(0, |entry| entry.until);
        until.saturating_sub(now()) as u32
    }

    pub fn renew(&mut self, token: &str) {
        let renewed = self.get(token).and_then(|entry| entry.renewed(now()));
        let held = self.held.get_mut(&sha256_hex(token.as_bytes()));
        if let Some((until, entry)) = renewed.zip(held) {
            entry.until = until;
            self.keep();
        }
    }

    pub fn alone(&mut self, token: &str, id: &str) -> usize {
        let own = sha256_hex(token.as_bytes());
        let before = self.held.len();
        self.held
            .retain(|key, each| *key == own || each.principal.id != id);
        let ended = before - self.held.len();
        if ended > 0 {
            self.keep();
        }
        ended
    }

    pub fn links(&self, person: &str, keys: bool) -> Vec<(Link, u64)> {
        let now = now();
        let theirs = self
            .held
            .values()
            .filter(|each| each.principal.id == person && each.until > now);
        let keys = |each: &&Entry| (kind(each) == Kind::Key) == keys;
        let kept = theirs.filter(keys).filter_map(|each| {
            let link = each.link.as_ref();
            let link = link.filter(|link| link.renews || link.client == KEY)?;
            Some((link.clone(), each.made))
        });
        let mut found: Vec<(Link, u64)> = kept.collect();
        found.sort_by(|a, b| (b.1, &a.0.id).cmp(&(a.1, &b.0.id)));
        found
    }

    pub fn unlink(&mut self, person: &str, link: &str) -> bool {
        let before = self.held.len();
        self.held.retain(|_, each| {
            let same = each.link.as_ref().is_some_and(|each| each.id == link);
            !(same && each.principal.id == person)
        });
        let ended = self.held.len() < before;
        if ended {
            self.keep();
        }
        ended
    }

    pub fn disconnect(&mut self, link: &str) {
        let before = self.held.len();
        self.held.retain(|_, each| {
            let same = each.link.as_ref().is_some_and(|each| each.id == link);
            !(same && kind(each) == Kind::App)
        });
        if self.held.len() < before {
            self.keep();
        }
    }

    pub fn remove(&mut self, token: &str) -> bool {
        let found = self.held.remove(&sha256_hex(token.as_bytes())).is_some();
        if found {
            self.keep();
        }
        found
    }
}

#[cfg(test)]
mod tests;
