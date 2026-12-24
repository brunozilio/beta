use super::{AUTO, CENTRAL, Place, busy};
use crate::card::Card;
use crate::flow::Flow;
use crate::lanes::placed;
use crate::machine::now;
use crate::showing::marked_note;
use crate::value::{figure, object, string, text, whole};
use json::Value;
use std::collections::HashMap;

pub(crate) const CHOSEN: &str = "worker";
const PLACED: &str = "place";
const AWAY: &str = "away";
const ABOUT: &str = "worker";
const WAIT: u64 = 15 * 60 * 1000;
const WHOLE: usize = 1_000;
const UNLIMITED: usize = 8;

pub(crate) fn place_of(card: &Card) -> String {
    let id = card.0.get(PLACED).map(|place| text(place, "id"));
    let id = id.filter(|id| !id.is_empty());
    id.unwrap_or(CENTRAL).to_string()
}

pub(super) fn chosen(card: &Card) -> Option<&str> {
    let chosen = card.text(CHOSEN);
    (!chosen.is_empty() && chosen != AUTO).then_some(chosen)
}

impl Place {
    fn ready(&self) -> bool {
        self.online && self.lacks.is_empty()
    }
}

fn filled(place: &Place, busy: &HashMap<String, usize>) -> usize {
    let busy = busy.get(&place.id).copied().unwrap_or(0);
    busy * WHOLE / place.limit.unwrap_or(UNLIMITED).max(1)
}

fn free(place: &Place, busy: &HashMap<String, usize>) -> bool {
    let busy = busy.get(&place.id).copied().unwrap_or(0);
    place.ready() && place.limit.is_none_or(|limit| busy < limit)
}

pub(crate) fn picked(
    card: &Card,
    places: &[Place],
    (busy, limited): (&HashMap<String, usize>, bool),
) -> Option<Place> {
    let fits = |place: &&Place| place.ready() && (!limited || free(place, busy));
    let online = |id: &str| places.iter().find(|place| place.id == id && place.ready());
    if let Some(place) = chosen(card).and_then(online) {
        return Some(place).filter(fits).cloned();
    }
    let now = place_of(card);
    let rank = |place: &&Place| {
        let away = place.id == CENTRAL;
        (filled(place, busy), place.id != now, away)
    };
    places.iter().filter(fits).min_by_key(rank).cloned()
}

fn moved(place: &Place, gone: Option<&str>) -> String {
    let name = &place.name;
    match (gone, place.id == CENTRAL) {
        (None, true) => "Running on the central server".to_string(),
        (None, false) => format!("Running on {name}"),
        (Some(gone), true) => {
            format!("{gone} did not come back; running on the central server")
        }
        (Some(gone), false) => format!("{gone} did not come back; running on {name}"),
    }
}

impl Flow {
    pub(crate) fn stationed(&self, card: &mut Card, place: &Place, why: Option<&str>) {
        let before = place_of(card);
        card.set(AWAY, Value::Null);
        if self.crew.write(card.id(), place, false).is_err() || before == place.id {
            return;
        }
        let set = match place.id == CENTRAL {
            true => Value::Null,
            false => object(vec![
                ("id", string(&place.id)),
                ("name", string(&place.name)),
            ]),
        };
        card.set(PLACED, set);
        let told = moved(place, why);
        card.push(marked_note(ABOUT, &told));
    }

    pub(crate) fn places(&self) -> Vec<Place> {
        self.places_with(self.lanes.building())
    }

    pub(super) fn places_with(&self, central: Option<usize>) -> Vec<Place> {
        let alone = self.crew.alone();
        let mut places = self.crew.places(central);
        if !alone && !self.sandboxed() {
            places.truncate(1);
        }
        places
    }

    pub(crate) fn relocated(&self, id: &str, why: Option<&str>) {
        let places = self.places();
        let busy = self.store.look(|cards| busy(cards, id));
        self.store.change(id, |card| {
            let found = picked(card, &places, (&busy, true));
            let found = found.or_else(|| picked(card, &places, (&busy, false)));
            if let Some(place) = found {
                self.stationed(card, &place, why);
            }
        });
    }

    pub(crate) fn chooses(&self, id: &str, worker: &str) -> Result<(), String> {
        let known = worker == AUTO || self.places().iter().any(|place| place.id == worker);
        if !known {
            return Err("that worker is no longer connected; choose another".to_string());
        }
        let runs = self.store.change(id, |card| {
            card.say(CHOSEN, worker);
            placed(card).is_some()
        });
        if runs == Some(true) {
            self.relocated(id, None);
        }
        self.admits();
        Ok(())
    }

    pub(crate) fn crews(&self) {
        let away = |card: &&Card| place_of(card) != CENTRAL || card.0.get(AWAY).is_some();
        let going = self.store.look(|cards| {
            let mine = cards.iter().filter(away);
            mine.map(|card| (card.id().to_string(), card.clone()))
                .collect::<Vec<_>>()
        });
        if going.is_empty() {
            return;
        }
        let places = self.places();
        for (id, card) in going {
            let at = place_of(&card);
            let place = places.iter().find(|place| place.id == at);
            let online = place.is_some_and(|place| place.online);
            let since = card.0.get(AWAY).and_then(|away| whole(away, "at"));
            let name = card.0.get(PLACED).map_or("", |place| text(place, "name"));
            let lacks = place.is_some_and(|place| place.online && !place.ready());
            match (online, since) {
                (true, _) if lacks && placed(&card).is_some() => self.unfit(&id, name),
                (true, Some(_)) => self.returned_to(&id, place),
                (false, None) if placed(&card).is_some() => self.lost(&id, (&at, name)),
                (false, Some(_)) if placed(&card).is_none() => {
                    self.store.change(&id, |card| card.set(AWAY, Value::Null));
                }
                (false, Some(since)) if now().saturating_sub(since as u64) >= WAIT => {
                    self.relocated(&id, Some(name));
                }
                (false, Some(_)) if place.is_none() => self.relocated(&id, None),
                _ => {}
            }
        }
    }

    fn unfit(&self, id: &str, name: &str) {
        let told = format!("{name} does not have the image the commands run in");
        self.store
            .change(id, |card| card.push(marked_note(ABOUT, &told)));
        self.relocated(id, None);
    }

    fn returned_to(&self, id: &str, place: Option<&Place>) {
        let Some(place) = place else {
            return;
        };
        self.store.change(id, |card| {
            self.stationed(card, place, None);
            card.push(marked_note(ABOUT, &format!("{} is back", place.name)));
        });
    }

    fn lost(&self, id: &str, (worker, name): (&str, &str)) {
        let place = Place {
            id: worker.to_string(),
            name: name.to_string(),
            limit: None,
            online: false,
            lacks: String::new(),
        };
        self.store.change(id, |card| {
            if self.crew.write(id, &place, true).is_ok() {
                card.set(AWAY, object(vec![("at", figure(now()))]));
                card.push(marked_note(
                    ABOUT,
                    &format!("Lost the connection to {name}; waiting for it"),
                ));
            }
        });
    }
}
