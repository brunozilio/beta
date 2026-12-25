use super::grafting::grafted;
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
use toolbox::drawing::{Drawing, TOOL, read};
use toolbox::prototype::Shown;

pub(super) enum Kept {
    Drawn(Drawing),
    Shown(Shown),
}

impl Kept {
    pub(super) fn value(&self) -> Value {
        match self {
            Kept::Drawn(drawing) => drawing.value(),
            Kept::Shown(shown) => shown.value(),
        }
    }
}

pub(super) fn kept((data, id): (&Path, &str), name: &str) -> Option<Kept> {
    if name.is_empty() || name.contains(['/', '\\']) {
        return None;
    }
    let text = fs::read_to_string(shelf(data, id).join(name)).ok()?;
    let value = json::parse(&text).ok()?;
    match value.get("shots") {
        Some(_) => Shown::read(&value).ok().map(Kept::Shown),
        None => read(&value).ok().map(Kept::Drawn),
    }
}

pub(super) fn of(data: &Path, card: &Card, item: &Value) -> Option<Kept> {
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
        if text(event, "name") != TOOL {
            let action = input.get("action").cloned().unwrap_or(Value::Null);
            set(&mut told, "input", object(vec![("action", action)]));
            return Some(told);
        }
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
        if let Some(Kept::Drawn(before)) = before {
            let joined = drawing.clone().carrying(&before);
            drawing = read(&joined.value()).map_or(drawing, |_| joined);
        }
        let folder = shelf(&self.data, id);
        private_folder(&folder)?;
        let name = format!("{}.json", self.random.uuid());
        write_whole(&folder.join(&name), &drawing.value().to_json())?;
        let mut input = summed(
            &name,
            (drawing.width, drawing.height),
            &drawing
                .decisions
                .iter()
                .map(|each| {
                    let options = each.options.iter().map(|idea| idea.name.as_str());
                    (each.name.as_str(), options.collect())
                })
                .collect::<Vec<_>>(),
        );
        set(&mut input, ASKS, asks);
        let mut item = object(vec![("input", input)]);
        let picks: Vec<Option<usize>> = settled.iter().map(|one| one.then_some(0)).collect();
        keep(&mut item, &picks);
        Ok(item.get("input").cloned().unwrap_or(Value::Null))
    }

    pub(crate) fn drawn(&self, card: &Card) -> (String, Vec<String>) {
        let Some(item) = latest(card).filter(|item| super::complete(item)) else {
            return Default::default();
        };
        let Some(drawing) = of(&self.data, card, item) else {
            return Default::default();
        };
        let picks: Vec<usize> = picks(item).into_iter().flatten().collect();
        let said = super::lines(item).join("\n");
        match drawing {
            Kept::Drawn(drawing) => {
                let page = drawing.composed(&picks);
                (pictured(&said, (drawing.width, &page)), Vec::new())
            }
            Kept::Shown(shown) => grafted(card, (&said, &shown.switch)),
        }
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
