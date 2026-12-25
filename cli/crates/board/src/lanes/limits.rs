use crate::card::Card;
use crate::crew::{self, CENTRAL};
use crate::due::turning;
use crate::leading::built;
use crate::opinion::reads;
use crate::starting;
use crate::store::write_whole;
use crate::value::{figure, object, string, whole};
use json::Value;
use std::fs;
use std::path::Path;

pub const PLAN: &str = "planning";
pub const BUILD: &str = "working";
pub const REVIEW: &str = "review";
pub const LANES: [&str; 3] = [PLAN, BUILD, REVIEW];
pub const MOST: usize = 64;
const KEPT: &str = "lanes.json";
const USUAL: usize = 4;
const PAUSED: &str = "paused";

pub fn lane_of(card: &Card) -> &'static str {
    if built(card) { BUILD } else { PLAN }
}

pub fn placed(card: &Card) -> Option<&'static str> {
    if let Some(lane) = starting::lane(card) {
        return LANES.into_iter().find(|each| *each == lane);
    }
    (card.is("state", "running") || turning(card)).then(|| lane_of(card))
}

pub fn seated(card: &Card) -> Option<&'static str> {
    placed(card).or_else(|| reads(card).then_some(REVIEW))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    stages: [Option<usize>; 3],
    central: Option<usize>,
    paused: [bool; 3],
}

fn at(lane: &str) -> usize {
    LANES.iter().position(|each| *each == lane).unwrap_or(0)
}

fn read(kept: &Value, name: &str, (most, usual): (usize, Option<usize>)) -> Option<usize> {
    if kept.get(name) == Some(&Value::Null) {
        return None;
    }
    let found = whole(kept, name).and_then(|limit| usize::try_from(limit).ok());
    found.filter(|limit| (1..=most).contains(limit)).or(usual)
}

fn stopped(kept: &Value, lane: &str) -> bool {
    match kept.get(PAUSED) {
        Some(Value::Bool(all)) => *all,
        Some(Value::Array(some)) => some.iter().any(|each| each.as_str() == Some(lane)),
        _ => false,
    }
}

fn told(limit: Option<usize>) -> Value {
    limit.map_or(Value::Null, |limit| figure(limit as u64))
}

impl Limits {
    pub fn load(data: &Path) -> Limits {
        let text = fs::read_to_string(data.join(KEPT)).unwrap_or_default();
        let kept = json::parse(&text).unwrap_or(Value::Null);
        let apart = kept.get(CENTRAL).is_some();
        let central = if apart { CENTRAL } else { BUILD };
        let stage = |lane| {
            let own = apart || lane != BUILD;
            read(&kept, lane, (MOST, None)).filter(|_| own)
        };
        Limits {
            stages: LANES.map(stage),
            central: read(&kept, central, (crew::MOST, Some(USUAL))),
            paused: LANES.map(|lane| stopped(&kept, lane)),
        }
    }

    pub fn of(&self, lane: &str) -> Option<usize> {
        self.stages[at(lane)]
    }

    pub fn set(&mut self, lane: &str, limit: Option<usize>) {
        self.stages[at(lane)] = limit;
    }

    pub fn central(&self) -> Option<usize> {
        self.central
    }

    pub fn set_central(&mut self, limit: Option<usize>) {
        self.central = limit;
    }

    pub fn paused(&self, lane: &str) -> bool {
        self.paused[at(lane)]
    }

    pub fn pause(&mut self, lane: &str, on: bool) {
        self.paused[at(lane)] = on;
    }

    pub fn value(&self, lane: &str) -> Value {
        told(self.of(lane))
    }

    pub fn save(&self, data: &Path) -> Result<(), String> {
        let each = |lane| (lane, self.value(lane));
        let mut kept: Vec<_> = LANES.into_iter().map(each).collect();
        kept.push((CENTRAL, told(self.central)));
        let paused = LANES.into_iter().filter(|lane| self.paused(lane));
        kept.push((PAUSED, Value::Array(paused.map(string).collect())));
        write_whole(&data.join(KEPT), &object(kept).to_json())
    }
}
