use super::filter::NONE;
use super::line::{From, Key, Session, sessions};
use super::shelf::Held;
use crate::card::Card;
use crate::owners::Owner;
use crate::value::text;
use json::Value;
use std::collections::HashMap;
use std::path::{Component, Path};

const ROOM: &str = "room";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tie {
    Task(usize),
    Deleted,
    Apart,
}

pub struct Ties<'a> {
    cards: &'a [Card],
    sessions: HashMap<&'a str, usize>,
    folders: HashMap<&'a str, usize>,
    rooms: HashMap<String, &'a str>,
    tasks: &'a Path,
    home: &'a Path,
}

fn last(path: &str) -> Option<&str> {
    Path::new(path).file_name()?.to_str()
}

fn first<'p>(root: &'p str, under: &Path) -> Option<&'p str> {
    let inside = Path::new(root).strip_prefix(under).ok()?;
    match inside.components().next()? {
        Component::Normal(name) => name.to_str(),
        _ => None,
    }
}

fn owner(card: &Card) -> &str {
    card.0.get("owner").map_or("", |owner| text(owner, "id"))
}

impl<'a> Ties<'a> {
    pub fn new(cards: &'a [Card], ids: &[&'a str], (home, tasks): (&'a Path, &'a Path)) -> Self {
        let mut ties = Ties {
            cards,
            sessions: HashMap::new(),
            folders: HashMap::new(),
            rooms: HashMap::new(),
            tasks,
            home,
        };
        for (at, card) in cards.iter().enumerate() {
            let kept = sessions(&card.0).iter().map(|each| text(each, "id"));
            for id in kept.chain([card.text("session")]) {
                ties.sessions.insert(id, at);
            }
            if let Some(folder) = last(card.text("worktree")) {
                ties.folders.insert(folder, at);
            }
        }
        for id in ids.iter().copied().chain(cards.iter().map(owner)) {
            let whose = Owner {
                id: id.to_string(),
                manages: false,
                runs_it: false,
            };
            let folder = whose.folder(home);
            if let Some(name) = folder.file_name().and_then(|name| name.to_str()) {
                ties.rooms.insert(name.to_string(), id);
            }
        }
        ties
    }

    pub fn of(&self, id: &str, session: &Session) -> Tie {
        let known = self.sessions.get(id).filter(|_| !id.is_empty());
        if let Some(at) = known {
            return Tie::Task(*at);
        }
        match first(&session.root, self.tasks) {
            Some(folder) => match self.folders.get(folder) {
                Some(at) => Tie::Task(*at),
                None => Tie::Deleted,
            },
            None => Tie::Apart,
        }
    }

    fn room(&self, root: &str) -> Option<&'a str> {
        let folder = Path::new(root);
        let whose = folder.parent()?.file_name()?.to_str()?;
        let inside = folder.starts_with(self.home) && folder.ends_with(ROOM);
        inside.then(|| self.rooms.get(whose).copied()).flatten()
    }

    pub fn person<'s>(&'s self, tie: Tie, session: &'s Session, key: &'s Key) -> &'s str {
        let found = match tie {
            Tie::Task(at) => owner(&self.cards[at]),
            _ => "",
        };
        let known = [found, &key.by, self.room(&session.root).unwrap_or_default()];
        let mut known = known.into_iter().filter(|id| !id.is_empty());
        known.next().unwrap_or(NONE)
    }

    pub fn squad(&self, tie: Tie) -> &str {
        match tie {
            Tie::Task(at) => Some(self.cards[at].text("project")),
            _ => None,
        }
        .filter(|squad| !squad.is_empty())
        .unwrap_or(NONE)
    }

    pub fn from(&self, tie: Tie, key: &Key) -> From {
        let runs_it = match tie {
            Tie::Task(at) => Owner::of(&self.cards[at]).is_some_and(|owner| owner.runs_it),
            _ => false,
        };
        match key.from {
            From::Unknown if runs_it => From::Server,
            from => from,
        }
    }

    pub fn unfiled(&self, held: &Held) -> Vec<(String, Session)> {
        let each = |card: &'a Card| sessions(&card.0).iter();
        let kept = self.cards.iter().flat_map(each);
        let missing = kept.filter(|each| !held.has(text(each, "id")));
        let told = |each: &Value| Some((text(each, "id").to_string(), Session::told(each)?));
        missing.filter_map(told).collect()
    }
}

pub fn people(cards: &[Card]) -> HashMap<&str, &str> {
    let named = cards.iter().filter_map(|card| card.0.get("owner"));
    named
        .map(|owner| (text(owner, "id"), text(owner, "name")))
        .collect()
}

#[cfg(test)]
mod tests;
