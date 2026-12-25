mod filter;
mod line;
mod models;
mod shelf;
mod squad;
mod tally;
mod ties;
mod work;

pub use shelf::Shelf;

use crate::board::Board;
use crate::card::Card;
use crate::projects::Project;
use crate::routes::{Call, Told, refuse};
use crate::value::{figure, object, set, string};
use access::Role;
use filter::{FACETS, Filter};
use json::Value;
use line::Sum;
use std::cmp::Ordering;
use std::collections::HashMap;
use tally::Tally;
use ties::{Ties, people};
use work::Worked;
pub(crate) use work::refused;

const SESSIONS: &str = "sessions";
const LISTED: usize = 200;
const TASKS: usize = 10;

struct Named<'a> {
    cards: &'a [Card],
    people: HashMap<&'a str, &'a str>,
    squads: &'a [Project],
}

fn time(at: Option<i64>) -> Value {
    at.map_or(Value::Null, |at| Value::Number(at as f64))
}

fn measured(sum: &Sum) -> Vec<(&'static str, Value)> {
    let maybe = |found: Option<f64>| found.map_or(Value::Null, Value::Number);
    vec![
        ("calls", figure(sum.calls)),
        ("unpriced", figure(sum.unpriced)),
        ("tokens", Value::Number(sum.tokens)),
        ("cost", maybe(sum.cost)),
        ("credits", maybe(sum.credits)),
    ]
}

fn larger(one: &Sum, other: &Sum) -> Ordering {
    let cost = |sum: &Sum| sum.cost.unwrap_or(0.0);
    let by_cost = cost(other).total_cmp(&cost(one));
    by_cost.then(other.tokens.total_cmp(&one.tokens))
}

fn ranked<K: Ord>(all: impl Iterator<Item = (K, Sum)>, most: usize) -> Vec<(K, Sum)> {
    let mut all: Vec<(K, Sum)> = all.collect();
    all.sort_by(|one, other| larger(&one.1, &other.1).then_with(|| one.0.cmp(&other.0)));
    all.truncate(most);
    all
}

fn each(all: &HashMap<String, Sum>) -> impl Iterator<Item = (&str, Sum)> {
    all.iter().map(|(id, sum)| (id.as_str(), *sum))
}

impl Named<'_> {
    fn name(&self, facet: &str, id: &str, tally: &Tally) -> String {
        let squad = |id: &str| self.squads.iter().find(|each| each.text("id") == id);
        let found = match facet {
            "who" => self.people.get(id).copied().unwrap_or_default(),
            "squad" => squad(id).map_or("", |squad| squad.text("name")),
            "model" => tally.names.get(id).map_or("", String::as_str),
            _ => "",
        };
        found.to_string()
    }

    fn facet(&self, at: usize, tally: &Tally) -> Value {
        let all = ranked(each(&tally.parts[at]), LISTED);
        let told = all.into_iter().map(|(id, sum)| {
            let mut fields = vec![
                ("id", string(id)),
                ("name", string(self.name(FACETS[at], id, tally))),
            ];
            fields.extend(measured(&sum));
            object(fields)
        });
        Value::Array(told.collect())
    }

    fn tasks(&self, tally: &Tally) -> Value {
        let all = tally.tasks.iter().map(|(at, sum)| (*at, *sum));
        let told = ranked(all, TASKS).into_iter().map(|(at, sum)| {
            let card = &self.cards[at];
            let owner = card.0.get("owner").cloned().unwrap_or(Value::Null);
            let mut fields = vec![
                ("id", string(card.id())),
                ("key", string(card.text("key"))),
                ("title", string(card.text("title"))),
                ("owner", owner),
                (
                    "squad",
                    string(self.name("squad", card.text("project"), tally)),
                ),
            ];
            fields.extend(measured(&sum));
            object(fields)
        });
        Value::Array(told.collect())
    }
}

fn bars(tally: &Tally) -> Value {
    let bar = |bar: &HashMap<String, Sum>| {
        let parts = bar.iter().map(|(id, sum)| {
            let cost = sum.cost.map_or(Value::Null, Value::Number);
            let parts = vec![cost, Value::Number(sum.tokens)];
            (id.clone(), Value::Array(parts))
        });
        Value::Object(parts.collect())
    };
    Value::Array(tally.bars.iter().map(bar).collect())
}

fn told(tally: &Tally, named: &Named, whole: bool) -> Value {
    let mut fields = measured(&tally.total);
    let priced = tally.tasks.values().filter(|sum| sum.cost.is_some());
    let sum = |sum: &Sum| object(measured(sum));
    let series = ranked(each(&tally.series), LISTED).into_iter();
    fields.extend([
        ("tasked", sum(&tally.tied)),
        ("count", figure(tally.tasks.len() as u64)),
        ("priced", figure(priced.count() as u64)),
        ("deleted", sum(&tally.deleted)),
        ("apart", sum(&tally.apart)),
        ("tasks", named.tasks(tally)),
        ("bars", bars(tally)),
        (
            "series",
            Value::Array(series.map(|(id, _)| string(id)).collect()),
        ),
        ("oldest", time(tally.oldest)),
        ("whole", Value::Bool(whole)),
    ]);
    fields.extend((0..FACETS.len()).map(|at| (FACETS[at], named.facet(at, tally))));
    object(fields)
}

impl Board {
    pub(crate) fn spending(&self, call: &Call) -> Told {
        let filter = Filter::asked(call.query).map_err(|why| refuse(400, &why))?;
        let me = call.person;
        let only = (!me.is_at_least(Role::Admin)).then_some(me.id.as_str());
        let cards = self.flow.store.all();
        let squads = self.flow.projects.all();
        let members = self.flow.people.all();
        let mut ids: Vec<&str> = members.iter().map(|each| each.name.as_str()).collect();
        ids.push(&me.id);
        let home = &self.flow.delivery.home;
        let tasks = self.flow.data.join(toolbox::tasks::FOLDER);
        let ties = Ties::new(&cards, &ids, (home, &tasks));
        let mut names = people(&cards);
        names.entry(me.id.as_str()).or_insert(me.name.as_str());
        let named = Named {
            cards: &cards,
            people: names,
            squads: &squads,
        };
        Ok(self.shelf.read(&home.join(SESSIONS), |held| {
            let rows = tally::rows(held, &ties, only);
            let mut told = told(&Tally::of(&rows, &filter), &named, held.whole());
            if filter.work && only.is_none() {
                let worked = Worked::of(&cards, (held, &ties), &filter);
                set(&mut told, "work", worked.value());
            }
            told
        }))
    }
}

#[cfg(test)]
mod tests;
