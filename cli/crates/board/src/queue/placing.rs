use super::{HELD, QUEUED, has};
use crate::asks::halted;
use crate::card::Card;
use crate::value::{holds, list, set, string, text};
use json::Value;

const MOST: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Known,
    Straight,
    Last,
    Answer,
    Behind,
}

fn queue(card: &Card) -> Vec<Value> {
    list(&card.0, QUEUED).to_vec()
}

pub fn taken(card: &mut Card, item: &str) -> Option<Value> {
    let mut all = queue(card);
    let at = all.iter().position(|each| text(each, "id") == item)?;
    let found = all.remove(at);
    card.set(QUEUED, Value::Array(all));
    Some(found)
}

pub fn first(card: &mut Card) -> Option<Value> {
    let id = list(&card.0, QUEUED)
        .first()
        .map(|each| text(each, "id").to_string())?;
    taken(card, &id)
}

fn unasked(card: &mut Card) {
    if !card.is("state", "waiting") {
        return;
    }
    let waits = |item: &&mut Value| {
        let pending = text(item, "kind") == "ask" && text(item, "status") == "pending";
        pending && text(item, "ask") != "review"
    };
    card.items_with(|items| {
        let asks = items.iter_mut().filter(waits);
        asks.for_each(|ask| set(ask, "status", string("expired")));
    });
    card.say("state", "running");
}

fn room(card: &Card) -> Result<(), String> {
    if list(&card.0, QUEUED).len() < MOST {
        return Ok(());
    }
    Err(format!(
        "{MOST} messages are already queued; send one now or wait for the agent"
    ))
}

pub fn add(card: &mut Card, made: Value) -> Result<(), String> {
    room(card)?;
    let mut all = queue(card);
    all.push(made);
    card.set(QUEUED, Value::Array(all));
    Ok(())
}

pub fn ahead(card: &mut Card, made: Value) {
    unasked(card);
    let mut all = queue(card);
    all.insert(0, made);
    card.set(QUEUED, Value::Array(all));
    card.set(HELD, Value::Bool(false));
}

pub fn asks(card: &Card, alive: bool) -> bool {
    alive && card.is("state", "waiting") && halted(card)
}

fn left(card: &Card) -> bool {
    !list(&card.0, QUEUED).is_empty() && !holds(card.0.get(HELD))
}

pub fn place(card: &Card, alive: bool) -> Place {
    match card.text("state") {
        "running" => Place::Last,
        _ if asks(card, alive) => Place::Answer,
        "idle" if left(card) => Place::Behind,
        _ => Place::Straight,
    }
}

pub fn put(card: &mut Card, made: Value, alive: bool) -> Result<Place, String> {
    let place = match has(card, text(&made, "id")) {
        true => Place::Known,
        false => place(card, alive),
    };
    match place {
        Place::Known | Place::Straight => {}
        Place::Answer => {
            room(card)?;
            ahead(card, made);
        }
        Place::Last | Place::Behind => add(card, made)?,
    }
    Ok(place)
}
