use crate::card::Card;
use crate::due::turning;
use crate::leading::built;
use crate::starting;
use crate::store::write_whole;
use crate::value::{figure, object, string, whole};
use json::Value;
use std::fs;
use std::path::Path;

pub const PLAN: &str = "planning";
pub const BUILD: &str = "working";
pub const LANES: [&str; 2] = [PLAN, BUILD];
pub const MOST: usize = 8;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    plan: Option<usize>,
    build: Option<usize>,
    paused: [bool; 2],
}

fn read(kept: &Value, lane: &str, usual: Option<usize>) -> Option<usize> {
    if kept.get(lane) == Some(&Value::Null) {
        return None;
    }
    let found = whole(kept, lane).and_then(|limit| usize::try_from(limit).ok());
    found.filter(|limit| (1..=MOST).contains(limit)).or(usual)
}

fn stopped(kept: &Value, lane: &str) -> bool {
    match kept.get(PAUSED) {
        Some(Value::Bool(all)) => *all,
        Some(Value::Array(some)) => some.iter().any(|each| each.as_str() == Some(lane)),
        _ => false,
    }
}

impl Limits {
    pub fn load(data: &Path) -> Limits {
        let text = fs::read_to_string(data.join(KEPT)).unwrap_or_default();
        let kept = json::parse(&text).unwrap_or(Value::Null);
        Limits {
            plan: read(&kept, PLAN, None),
            build: read(&kept, BUILD, Some(USUAL)),
            paused: LANES.map(|lane| stopped(&kept, lane)),
        }
    }

    pub fn of(&self, lane: &str) -> Option<usize> {
        if lane == PLAN { self.plan } else { self.build }
    }

    pub fn set(&mut self, lane: &str, limit: Option<usize>) {
        if lane == PLAN {
            self.plan = limit;
        } else {
            self.build = limit;
        }
    }

    pub fn paused(&self, lane: &str) -> bool {
        self.paused[usize::from(lane == BUILD)]
    }

    pub fn pause(&mut self, lane: &str, on: bool) {
        self.paused[usize::from(lane == BUILD)] = on;
    }

    pub fn value(&self, lane: &str) -> Value {
        self.of(lane)
            .map_or(Value::Null, |limit| figure(limit as u64))
    }

    pub fn save(&self, data: &Path) -> Result<(), String> {
        let each = |lane| (lane, self.value(lane));
        let mut kept: Vec<_> = LANES.into_iter().map(each).collect();
        let paused = LANES.into_iter().filter(|lane| self.paused(lane));
        kept.push((PAUSED, Value::Array(paused.map(string).collect())));
        write_whole(&data.join(KEPT), &object(kept).to_json())
    }
}
