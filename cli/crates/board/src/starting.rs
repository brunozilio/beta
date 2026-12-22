use crate::card::Card;
use crate::images;
use crate::resuming::CARRY_ON;
use crate::runner::commanded;
use crate::value::{object, string, text};
use json::Value;

const STARTING: &str = "starting";
const UNHEARD: &str = "unheard";

pub type Said = (String, Vec<String>);

fn held<'a>(card: &'a Card, name: &str) -> Option<&'a Value> {
    card.0.get(name).filter(|held| **held != Value::Null)
}

pub fn starts(card: &Card) -> bool {
    held(card, STARTING).is_some()
}

pub fn unheard(card: &Card) -> bool {
    held(card, UNHEARD).is_some()
}

pub fn begin(card: &mut Card, (words, pictures): (&str, &[String])) {
    let said = vec![("text", string(words)), ("images", images::named(pictures))];
    card.set(STARTING, object(said));
}

pub fn begun(card: &mut Card) {
    if starts(card) {
        card.set(STARTING, Value::Null);
    }
}

pub fn left(card: &mut Card) -> bool {
    let Some(said) = held(card, STARTING).cloned() else {
        return false;
    };
    card.set(STARTING, Value::Null);
    if !text(&said, "text").is_empty() {
        card.set(UNHEARD, said);
    }
    true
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
