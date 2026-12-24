use crate::card::Card;
use crate::fixing::{FIXING, said_before};
use crate::images;
use crate::resuming::CARRY_ON;
use crate::runner::commanded;
use crate::serving::NEEDS;
use crate::value::{object, set, string, text};
use json::Value;

const STARTING: &str = "starting";
const UNHEARD: &str = "unheard";

pub type Said = (String, Vec<String>);

fn held<'a>(card: &'a Card, name: &str) -> Option<&'a Value> {
    card.0.get(name).filter(|held| **held != Value::Null)
}

pub fn starting(card: &Card) -> Option<&Value> {
    held(card, STARTING)
}

pub fn starts(card: &Card) -> bool {
    starting(card).is_some()
}

pub fn unheard(card: &Card) -> bool {
    held(card, UNHEARD).is_some()
}

fn said(words: &str, pictures: &[String]) -> Vec<(&'static str, Value)> {
    vec![("text", string(words)), ("images", images::named(pictures))]
}

pub fn begin(card: &mut Card, (words, pictures): (&str, &[String]), lane: &str) {
    let mut said = said(words, pictures);
    said.push(("lane", string(lane)));
    card.set(STARTING, object(said));
    if !card.text(NEEDS).is_empty() {
        card.say(NEEDS, "");
    }
}

pub fn lane(card: &Card) -> Option<&str> {
    held(card, STARTING).map(|held| text(held, "lane"))
}

pub fn missed(card: &mut Card, (words, pictures): (&str, &[String])) {
    if !words.is_empty() {
        card.set(UNHEARD, object(said(words, pictures)));
    }
}

pub fn begun(card: &mut Card) {
    if starts(card) {
        card.set(STARTING, Value::Null);
    }
}

pub fn left(card: &mut Card) -> bool {
    let Some(mut said) = held(card, STARTING).cloned() else {
        return false;
    };
    let words = text(&said, "text").to_string();
    let before = said_before(card, &words);
    if before != words {
        card.set(FIXING, Value::Null);
    }
    card.set(STARTING, Value::Null);
    set(&mut said, "text", string(before));
    if !before.is_empty() {
        card.set(UNHEARD, said);
    }
    words.is_empty() || !before.is_empty()
}

pub fn joined(card: &mut Card, (words, mut pictures): Said) -> Said {
    let Some(former) = held(card, UNHEARD).cloned() else {
        return (words, pictures);
    };
    let before = text(&former, "text");
    let words = match words.as_str() {
        CARRY_ON => before.to_string(),
        words if commanded(words) || commanded(before) => return (words.to_string(), pictures),
        words => format!("{before}\n\n{words}"),
    };
    card.set(UNHEARD, Value::Null);
    let mut all = images::names(&former);
    all.append(&mut pictures);
    (words, all)
}

#[cfg(test)]
mod tests;
