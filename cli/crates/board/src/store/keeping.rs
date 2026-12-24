use super::{private_folder, write_whole};
use crate::card::Card;
use crate::opinion::print;
use crate::value::{object, string, text};
use json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const WHOLE: Duration = Duration::from_secs(60);
const FILE: &str = "cards.json";
const CHANGED: &str = "cards.changed";
const OF: &str = "of";
const CARD: &str = "card";

pub struct Keeping {
    file: PathBuf,
    changed: PathBuf,
    of: String,
    since: Instant,
}

fn listed(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).collect()
}

fn alone(file: &Path, of: &str) -> Option<Card> {
    if file.extension().is_none_or(|named| named != "json") {
        return None;
    }
    let held = json::parse(&fs::read_to_string(file).ok()?).ok()?;
    let card = held.get(CARD).cloned().map(Card)?;
    (text(&held, OF) == of && !card.id().is_empty()).then_some(card)
}

fn laid(cards: &mut Vec<Card>, card: Card) {
    match cards.iter_mut().find(|each| each.id() == card.id()) {
        Some(before) => *before = card,
        None => cards.push(card),
    }
}

impl Keeping {
    pub fn open(folder: &Path) -> Result<(Keeping, Vec<Card>), String> {
        let mut keeping = Keeping {
            file: folder.join(FILE),
            changed: folder.join(CHANGED),
            of: String::new(),
            since: Instant::now(),
        };
        let cards = keeping.read()?;
        Ok((keeping, cards))
    }

    fn read(&mut self) -> Result<Vec<Card>, String> {
        if !self.file.exists() {
            return Ok(Vec::new());
        }
        let unread = |why: String| {
            format!(
                "cannot read {}: {why}; fix or move that file",
                self.file.display()
            )
        };
        let text = fs::read_to_string(&self.file).map_err(|error| unread(error.to_string()))?;
        let Value::Array(cards) = json::parse(&text).map_err(unread)? else {
            return Err(unread("it is not a list".to_string()));
        };
        self.of = print(&text);
        let mut cards: Vec<Card> = cards.into_iter().map(Card).collect();
        let changed = listed(&self.changed).into_iter();
        let changed = changed.filter_map(|file| alone(&file, &self.of));
        changed.for_each(|card| laid(&mut cards, card));
        Ok(cards)
    }

    pub fn aged(&self) -> bool {
        self.of.is_empty() || self.since.elapsed() >= WHOLE
    }

    pub fn whole(&mut self, cards: Vec<Card>) {
        let cards = cards.into_iter().map(|card| card.0).collect();
        let text = Value::Array(cards).to_json();
        self.since = Instant::now();
        if write_whole(&self.file, &text).is_err() {
            self.of.clear();
            return;
        }
        self.of = print(&text);
        for file in listed(&self.changed) {
            let _ = fs::remove_file(file);
        }
    }

    pub fn some(&self, cards: Vec<Card>) -> Result<(), String> {
        private_folder(&self.changed)?;
        for card in cards {
            let file = self.changed.join(format!("{}.json", print(card.id())));
            let held = object(vec![(OF, string(&self.of)), (CARD, card.0)]);
            write_whole(&file, &held.to_json())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
