use super::shelf::{folder, names, rounds};
use crate::board::{Asked, Board, Reply};
use crate::people::Person;
use crate::web::asked;
use std::fs;
use toolbox::pieces::{drawn, ending, media};

const ROUTE: &str = "/piece";
const WORDS: &str = "text/plain;charset=utf-8";

impl Board {
    pub(crate) fn pieced(&self, wanted: &Asked, person: &Person) -> Option<Reply> {
        let inside = wanted.path.strip_prefix("/api/cards/")?;
        let id = inside.strip_suffix(ROUTE)?;
        if wanted.method != "GET" || !person.may("GET /api/cards/:id/piece") {
            return None;
        }
        let card = self.flow.store.get(id).filter(|card| person.sees(card))?;
        let held = names(rounds(&card));
        let name = asked(wanted.query, "name").filter(|name| held.contains(name))?;
        let body = fs::read(folder(&self.flow.data, card.id()).join(&name)).ok()?;
        let ending = ending(&name)?;
        Some(Reply {
            status: 200,
            kind: if drawn(ending) { WORDS } else { media(ending) },
            body,
            lasting: false,
        })
    }
}
