use crate::card::Card;
use crate::spending::refused;
use crate::value::{cut, text, whole};
use json::Value;

pub const FAIL: &str = "fail";
pub const LOOP: &str = "loop";
pub const FIELD: &str = "engineer";
pub const WINDOW: u64 = 12 * 60 * 60 * 1000;
const GUARDED: &str = "blocked by the ";
const LOOPS: [&str; 4] = ["loop", "cycle", "retry", "failures"];
const REPEATED: [&str; 2] = ["retry", "failures"];
const STOPPED: &str = "\nBatch stopped at action ";
const WHY: usize = 400;
const CAUSE: usize = 120;
const NAME: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miss {
    pub id: String,
    pub at: u64,
    pub kind: &'static str,
    pub tool: String,
    pub why: String,
    pub cause: String,
    pub exits: bool,
    pub card: String,
    pub title: String,
}

impl Miss {
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.kind, self.tool, self.cause)
    }
}

fn guard(output: &str) -> Option<&'static str> {
    let rest = output.strip_prefix(GUARDED)?;
    LOOPS.into_iter().find(|name| {
        let rest = rest.strip_prefix(name);
        rest.is_some_and(|rest| rest.starts_with(" guardrail"))
    })
}

fn after_failures(miss: &Miss) -> bool {
    guard(&miss.why).is_some_and(|name| REPEATED.contains(&name))
}

fn traced(card: &Card) -> Vec<Miss> {
    let mut told = Vec::new();
    let mut behind: Option<Miss> = None;
    for item in card.items().iter().filter(|item| failed(item)) {
        let mut found = miss(card, item);
        if let Some(miss) = found.as_mut().filter(|miss| after_failures(miss)) {
            let same = |one: &&Miss| one.kind == FAIL && one.tool == miss.tool && !one.exits;
            if let Some(one) = behind.as_ref().filter(same) {
                (miss.kind, miss.exits) = (FAIL, false);
                (miss.why, miss.cause) = (one.why.clone(), one.cause.clone());
            }
        }
        told.extend(found.clone());
        behind = found;
    }
    told
}

fn failed(item: &Value) -> bool {
    text(item, "kind") == "tool"
        && text(item, "status") == "failed"
        && item.get("ok") == Some(&Value::Bool(false))
}

fn varies(word: &str) -> bool {
    word.contains(['/', '\\', '"', '\'', '`', '<', '>', '='])
        || word.bytes().any(|byte| byte.is_ascii_digit())
}

fn cause(said: &str) -> String {
    let words = said.split_whitespace().filter(|word| !varies(word));
    let words: Vec<&str> = words.collect();
    cut(&words.join(" ").to_lowercase(), CAUSE)
}

fn program(item: &Value) -> String {
    let command = item.get("input").map_or("", |input| text(input, "command"));
    let mut words = command
        .split_whitespace()
        .filter(|word| !word.contains('='));
    words.next().unwrap_or_default().to_string()
}

fn first(output: &str) -> &str {
    let mut lines = output.lines().map(str::trim);
    lines.find(|line| !line.is_empty()).unwrap_or_default()
}

fn step(output: &str) -> Option<&str> {
    let (_, stopped) = output.rsplit_once(STOPPED)?;
    let mut words = stopped.split([' ', '.', ';']);
    let (at, total) = (words.next()?, words.nth(1)?);
    let begins = output.rfind(&format!("[{at}/{total}] "))?;
    output.get(begins..)
}

pub fn failing(output: &str) -> &str {
    let output = output.trim();
    step(output).unwrap_or(output)
}

fn miss(card: &Card, item: &Value) -> Option<Miss> {
    let output = failing(text(item, "output"));
    let loops = guard(output).is_some();
    let kept = output.is_empty()
        || refused(output)
        || (output.starts_with(GUARDED) && !loops)
        || item.get("tests").is_some();
    if !failed(item) || kept {
        return None;
    }
    let exits = whole(item, "exit").is_some();
    let why = match text(item, "why") {
        "" => first(output),
        why => why,
    };
    let cause = match loops || exits {
        true => cause(&format!("{} {why}", program(item))),
        false => cause(why),
    };
    Some(Miss {
        id: text(item, "id").to_string(),
        at: whole(item, "at")?.unsigned_abs(),
        kind: if loops { LOOP } else { FAIL },
        tool: cut(text(item, "name"), NAME),
        why: cut(output, WHY),
        cause,
        exits: exits && !loops,
        card: card.id().to_string(),
        title: card.text("title").to_string(),
    })
}

pub fn all(cards: &[Card], now: u64) -> Vec<Miss> {
    let since = now.saturating_sub(WINDOW);
    let fresh = |card: &&Card| card.updated() >= since as f64 && card.text(FIELD).is_empty();
    let own = |card: &Card| {
        let found = traced(card).into_iter();
        found.filter(|miss| miss.at >= since).collect::<Vec<_>>()
    };
    let mut found: Vec<Miss> = cards.iter().filter(fresh).flat_map(own).collect();
    found.sort_by_key(|miss| miss.at);
    found
}
