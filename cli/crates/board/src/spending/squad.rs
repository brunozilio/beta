use super::filter::{FACETS, Filter};
use super::tally::{Tally, rows};
use super::ties::{Ties, people};
use super::{SESSIONS, each, ranked, time};
use crate::audit::timed;
use crate::board::Board;
use crate::routes::{Call, Told, refuse};
use crate::value::{object, string};
use access::Role;
use json::Value;

const WHO: usize = 0;
const SQUAD: usize = 1;
const PEOPLE: usize = 50;
const GONE: &str = "that squad no longer exists; reload the page";

impl Board {
    pub(crate) fn squad_spent(&self, call: &Call) -> Told {
        let person = call.person;
        let squad = self.flow.projects.get(call.id);
        let squad = squad.filter(|squad| person.finds(squad));
        let squad = squad.ok_or_else(|| refuse(404, GONE))?;
        let manages = person.is_at_least(Role::Admin);
        let limit = squad.0.get("limit").cloned().unwrap_or(Value::Null);
        if !manages && limit == Value::Null {
            return Ok(object(vec![("limit", limit)]));
        }
        let mut parts: [String; FACETS.len()] = Default::default();
        parts[SQUAD] = call.id.to_string();
        let filter = Filter {
            parts,
            since: timed(call.query, "since").map_err(|why| refuse(400, &why))?,
            ..Filter::default()
        };
        let cards = self.flow.store.all();
        let home = &self.flow.delivery.home;
        let tasks = self.flow.data.join(toolbox::tasks::FOLDER);
        let ties = Ties::new(&cards, &[], (home, &tasks));
        let tally = self.shelf.read(&home.join(SESSIONS), |held| {
            Tally::of(&rows(held, &ties, None), &filter)
        });
        let mut fields = vec![
            ("limit", limit),
            ("spent", Value::Number(tally.total.cost.unwrap_or(0.0))),
            ("since", time(filter.since)),
        ];
        if manages {
            let names = people(&cards);
            let told = ranked(each(&tally.parts[WHO]), PEOPLE).into_iter();
            let told = told.map(|(id, sum)| {
                object(vec![
                    ("id", string(id)),
                    ("name", string(names.get(id).copied().unwrap_or(""))),
                    ("spent", Value::Number(sum.cost.unwrap_or(0.0))),
                ])
            });
            fields.push(("who", Value::Array(told.collect())));
        }
        Ok(object(fields))
    }
}
