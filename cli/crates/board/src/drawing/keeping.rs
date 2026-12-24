use super::{ASKS, FILE, input, is, keep, latest, picks, summed};
use crate::card::Card;
use crate::flow::Flow;
use crate::images::shelf;
use crate::prompts::pictured;
use crate::store::{private_folder, write_whole};
use crate::value::{object, set, string, text};
use json::Value;
use std::fs;
use std::path::Path;
use toolbox::drawing::{Drawing, read};

pub(super) fn kept((data, id): (&Path, &str), name: &str) -> Option<Drawing> {
    if name.is_empty() || name.contains(['/', '\\']) {
        return None;
    }
    let text = fs::read_to_string(shelf(data, id).join(name)).ok()?;
    read(&json::parse(&text).ok()?).ok()
}

pub(super) fn of(data: &Path, card: &Card, item: &Value) -> Option<Drawing> {
    kept((data, card.id()), super::file(item))
}

impl Flow {
    pub(crate) fn draws(&self, id: &str, event: &Value) -> Option<Value> {
        let named = object(vec![
            ("kind", string("tool")),
            ("name", event.get("name").cloned().unwrap_or(Value::Null)),
        ]);
        if text(event, "type") != "tool_use" || !is(&named) {
            return None;
        }
        let mut told = event.clone();
        let input = event.get("input").unwrap_or(&Value::Null);
        let input = self
            .sketched(id, input)
            .unwrap_or_else(|_| object(Vec::new()));
        set(&mut told, "input", input);
        Some(told)
    }

    fn sketched(&self, id: &str, given: &Value) -> Result<Value, String> {
        let card = self.card(id)?;
        let mut drawing = read(given)?;
        let settled: Vec<bool> = drawing.decisions.iter().map(|each| !each.open()).collect();
        let asks = drawing.decisions.iter().filter(|each| each.open());
        let asks = Value::Array(asks.map(|each| string(&each.name)).collect());
        let before = latest(&card).and_then(|item| of(&self.data, &card, item));
        if let Some(before) = before {
            let joined = drawing.clone().carrying(&before);
            drawing = read(&joined.value()).map_or(drawing, |_| joined);
        }
        let folder = shelf(&self.data, id);
        private_folder(&folder)?;
        let name = format!("{}.json", self.random.uuid());
        write_whole(&folder.join(&name), &drawing.value().to_json())?;
        let mut input = summed(&name, &drawing);
        set(&mut input, ASKS, asks);
        let mut item = object(vec![("input", input)]);
        let picks: Vec<Option<usize>> = settled.iter().map(|one| one.then_some(0)).collect();
        keep(&mut item, &picks);
        Ok(item.get("input").cloned().unwrap_or(Value::Null))
    }

    pub(crate) fn drawn(&self, card: &Card) -> String {
        let Some(item) = latest(card).filter(|item| super::complete(item)) else {
            return String::new();
        };
        let Some(drawing) = of(&self.data, card, item) else {
            return String::new();
        };
        let picks: Vec<usize> = picks(item).into_iter().flatten().collect();
        let page = drawing.composed(&picks);
        pictured(&super::lines(item).join("\n"), (drawing.width, &page))
    }
}

pub(super) fn belongs(card: &Card, name: &str) -> bool {
    let mut items = card.items().iter().filter(|item| is(item));
    items.any(|item| {
        item.get("input")
            .is_some_and(|input| text(input, FILE) == name)
            && !input(item, "decisions").is_empty()
    })
}
