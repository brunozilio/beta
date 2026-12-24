use crate::autonomy::cut;
use crate::card::{Card, LEFT, spoken};
use crate::clock;
use crate::drawing;
use crate::exits::settled;
use crate::fixing::dropped;
use crate::jobs::lost;
use crate::opinion;
use crate::reviewing;
use crate::starting;
use json::Value;

pub fn woken(mut card: Card) -> Card {
    clock::woken(&mut card.0);
    let planned = card.is("state", "waiting") && card.is("planState", "pending");
    let planned = planned || drawing::rests(&card);
    let unheard = match cut(&mut card) {
        true => starting::unheard(&card),
        false => starting::left(&mut card),
    };
    let working = (card.works() && !planned) || unheard;
    if working {
        card.say("state", "failed");
    }
    if card.is("state", "waiting") && !planned && !working {
        card.say("state", "idle");
    }
    match drawing::rests(&card) {
        true => drawing::woken(&mut card, |items| settled(items)),
        false => card.items_with(|items| settled(items)),
    }
    opinion::woken(&mut card);
    reviewing::woken(&mut card);
    dropped(&mut card);
    lost(&mut card);
    if working {
        card.push(spoken("error", LEFT));
    }
    let session = card.0.get("session");
    if session.is_none_or(|each| *each == Value::Null) {
        card.say("session", "");
    }
    if !card.allows_edits() {
        card.set("allowEdits", Value::Bool(false));
    }
    card
}
