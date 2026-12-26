use crate::owners::Owner;
use crate::people::Person;
use crate::store::write_whole;
use crate::value::{figure, list, object, set, string, text};
use encoding::sha256::sha256_hex;
use json::Value;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

const FILE: &str = "tools.json";
const ASKS: &str = "asks";
const MOST: usize = 40;
const HELD_MOST: usize = 200;
const NAMED: usize = 64;
const KEYED: usize = 32;
const LONGEST: usize = 300;
const WAITS: &str = "waiting";
const GIVEN: &str = "approved";
const REFUSED: &str = "refused";

static HELD: Mutex<()> = Mutex::new(());

pub struct Wanted {
    pub tool: String,
    pub label: String,
    pub url: String,
    pub servers: Vec<Value>,
}

fn held() -> MutexGuard<'static, ()> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

fn load(data: &Path) -> Result<Vec<Value>, String> {
    let file = data.join(FILE);
    if !file.exists() {
        return Ok(Vec::new());
    }
    let read = std::fs::read_to_string(&file).map_err(|error| error.to_string());
    let read = read.and_then(|text| json::parse(&text));
    read.map(|all| list(&all, ASKS).to_vec())
        .map_err(|why| format!("cannot read {}: {why}; fix or remove it", file.display()))
}

fn save(data: &Path, all: Vec<Value>) -> Result<(), String> {
    let all = object(vec![(ASKS, Value::Array(all))]);
    write_whole(&data.join(FILE), &all.to_json())
}

fn of(ask: &Value, who: &str) -> bool {
    text(ask, "who") == who
}

fn is(ask: &Value, state: &str) -> bool {
    text(ask, "state") == state
}

fn addressed(tool: &str, url: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
    let named = !tool.is_empty() && tool.len() <= NAMED && tool.bytes().all(plain);
    let host = url.strip_prefix("https://").unwrap_or_default();
    let clean = |letter: char| letter.is_ascii_graphic() && letter != '@' && letter != '\\';
    named && !host.is_empty() && url.len() <= LONGEST && host.chars().all(clean)
}

pub fn wanted(catalog: &[Value], tool: &str, url: &str) -> Result<Wanted, String> {
    if let Some(known) = catalog.iter().find(|each| text(each, "name") == tool) {
        return Ok(Wanted {
            tool: tool.to_string(),
            label: text(known, "label").to_string(),
            url: String::new(),
            servers: list(known, "servers").to_vec(),
        });
    }
    if !addressed(tool, url) {
        return Err("give the name of the tool and its https:// address".to_string());
    }
    Ok(Wanted {
        tool: tool.to_string(),
        label: url.trim_start_matches("https://").to_string(),
        url: url.to_string(),
        servers: Vec::new(),
    })
}

pub fn ask(data: &Path, person: &Person, wanted: Wanted, now: u64) -> Result<(), String> {
    let _held = held();
    let mut all = load(data)?;
    let again = |each: &Value| of(each, &person.id) && text(each, "tool") == wanted.tool;
    all.retain(|each| !again(each) || is(each, GIVEN));
    let mine = |state: &str| {
        let mine = all
            .iter()
            .filter(|each| of(each, &person.id) && is(each, state));
        mine.count()
    };
    if mine(GIVEN) >= HELD_MOST && !all.iter().any(again) {
        return Err(format!(
            "at most {HELD_MOST} approved tools for each person"
        ));
    }
    if mine(WAITS) >= MOST {
        return Err(format!("at most {MOST} requests waiting for each person"));
    }
    let mut left = (mine(REFUSED) + 1).saturating_sub(MOST);
    all.retain(|each| {
        let old = left > 0 && of(each, &person.id) && is(each, REFUSED);
        left -= usize::from(old);
        !old
    });
    let id = format!("{}:{}:{now}", person.id, wanted.tool);
    all.push(object(vec![
        ("id", string(&id)),
        ("key", string(&sha256_hex(id.as_bytes())[..KEYED])),
        ("who", string(&person.id)),
        ("name", string(&person.name)),
        ("tool", string(&wanted.tool)),
        ("label", string(&wanted.label)),
        ("url", string(&wanted.url)),
        ("servers", Value::Array(wanted.servers)),
        ("state", string(WAITS)),
        ("changes", Value::Bool(false)),
        ("at", figure(now)),
    ]));
    save(data, all)
}

pub fn decide(
    data: &Path,
    (id, by): (&str, &str),
    (approves, changes): (bool, bool),
) -> Result<Option<String>, String> {
    let _held = held();
    let mut all = load(data)?;
    let found = all
        .iter()
        .find(|each| text(each, "id") == id && is(each, WAITS));
    let Some(mut now) = found.cloned() else {
        return Ok(None);
    };
    let who = text(&now, "who").to_string();
    let same = |each: &Value| of(each, &who) && text(each, "tool") == text(&now, "tool");
    all.retain(|each| !same(each) || (!approves && is(each, GIVEN)));
    let state = if approves { GIVEN } else { REFUSED };
    set(&mut now, "state", string(state));
    set(&mut now, "changes", Value::Bool(approves && changes));
    set(&mut now, "by", string(by));
    all.push(now);
    save(data, all)?;
    Ok(Some(who))
}

pub fn forget(data: &Path, who: &str) -> Result<(), String> {
    let _held = held();
    let mut all = load(data)?;
    all.retain(|each| !of(each, who));
    save(data, all)
}

pub fn given(data: &Path, who: &str) -> Result<Value, String> {
    let all = load(data)?.into_iter();
    let given = all.filter(|each| of(each, who) && is(each, GIVEN));
    let told = given.map(|each| {
        let kept = |name: &'static str| (name, each.get(name).cloned().unwrap_or(Value::Null));
        object(vec![
            ("name", string(text(&each, "tool"))),
            kept("url"),
            kept("servers"),
            kept("changes"),
        ])
    });
    Ok(Value::Array(told.collect()))
}

pub fn changes(data: &Path, owner: &Owner, tool: &str) -> Result<bool, String> {
    if owner.manages {
        return Ok(true);
    }
    let given = given(data, &owner.id)?;
    let known = given.as_array().unwrap_or_default().iter();
    let mut known = known.filter(|each| text(each, "name") == tool);
    Ok(known.all(|each| each.get("changes") == Some(&Value::Bool(true))))
}

pub fn shown(
    data: &Path,
    person: &Person,
    decides: bool,
    enters: impl Fn(&str) -> bool,
) -> Result<Value, String> {
    let sees = |each: &Value| match decides {
        true => is(each, WAITS) && enters(text(each, "who")),
        false => of(each, &person.id),
    };
    let all = load(data)?.into_iter().filter(sees);
    Ok(Value::Array(all.collect()))
}

#[cfg(test)]
mod tests;
