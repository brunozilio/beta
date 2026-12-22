use super::{Scope, shapes};
use crate::board::Board;
use crate::card::{COLUMNS, Card};
use crate::catalog::{self, Effect, Field, Group, Kind, TASK, Tool, may, must};
use crate::people::Person;
use crate::value::{object, set, string, text};
use access::Role;
use json::Value;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

const MOST: usize = 50;
const ITEMS: usize = 20;
const LONGEST_WAIT: u64 = 50;
const STATES: Kind = Kind::Pick(&["idle", "running", "waiting", "failed"]);

const fn reads(name: &'static str, about: &'static str, fields: &'static [Field]) -> Tool {
    Tool {
        name,
        group: Group::See,
        effect: Effect::Reads,
        about,
        fields,
    }
}

pub const ALL: [Tool; 6] = [
    reads(
        "list_tasks",
        "List the board's tasks, the last changed first, 50 at most at a time.",
        &[
            may("column", Kind::Pick(&COLUMNS), "Only this column"),
            may("state", STATES, "Only this state; waiting needs an answer"),
            may("project", Kind::Text, "Only this squad's id"),
            may(
                "words",
                Kind::Text,
                "Only titles and keys that hold these words",
            ),
            may("from", Kind::Whole, "Where to go on, from next"),
        ],
    ),
    reads(
        "get_task",
        "Read a task: its plan, what it waits for and the end of its conversation.",
        &[
            TASK,
            may(
                "before",
                Kind::Whole,
                "Read earlier items, from before in the last answer",
            ),
            may(
                "count",
                Kind::Whole,
                "How many items, 50 at most; 20 when missing",
            ),
        ],
    ),
    reads(
        "wait_for_task",
        "Wait until a task's agent stops or needs an answer, 50 seconds at most. Call it again while it still runs.",
        &[
            TASK,
            may("seconds", Kind::Whole, "How long to wait; 50 when missing"),
        ],
    ),
    reads(
        "list_squads",
        "List the squads and which one is current.",
        &[],
    ),
    reads(
        "get_options",
        "Read the people a task can be given to, the models it can use and what only the person can do.",
        &[],
    ),
    Tool {
        name: "connect_account",
        group: Group::Accounts,
        effect: Effect::Reads,
        about: "Get the page where the person connects an AI provider, a service or an MCP server. Never ask them for a password or a token.",
        fields: &[must("service", Kind::Text, "What to connect")],
    },
];

pub fn offered(tool: &Tool, person: &Person, scope: &Scope) -> bool {
    let accounts = tool.group == Group::Accounts;
    let whole = scope.squad.is_none() && person.is_at_least(Role::Operator);
    scope.groups.contains(&tool.group) && (!accounts || whole)
}

fn number(given: &Value, name: &str) -> Option<usize> {
    let found = given.get(name).and_then(Value::as_f64);
    found.filter(|at| *at >= 0.0).map(|at| at as usize)
}

fn fits(card: &Card, given: &Value) -> bool {
    let same = |name: &str| given.get(name).is_none() || card.is(name, text(given, name));
    let words = text(given, "words").to_lowercase();
    let named = ["title", "key"].map(|name| card.text(name).to_lowercase());
    let holds = words.is_empty() || named.iter().any(|name| name.contains(&words));
    same("column") && same("state") && same("project") && holds
}

impl Board {
    fn seen(&self, person: &Person, scope: &Scope, id: &str) -> Result<Card, String> {
        let card = self.flow.store.get(id).filter(|card| {
            let inside = scope
                .squad
                .as_ref()
                .is_none_or(|squad| card.is("project", squad));
            inside && person.sees(card)
        });
        card.ok_or_else(|| "no such task".to_string())
    }

    fn tasks_listed(&self, person: &Person, scope: &Scope, given: &Value) -> Value {
        let mut cards = self.flow.store.all();
        cards.retain(|card| {
            let inside = scope
                .squad
                .as_ref()
                .is_none_or(|squad| card.is("project", squad));
            inside && person.sees(card) && fits(card, given)
        });
        cards.sort_by(|a, b| b.updated().total_cmp(&a.updated()));
        let all = cards.iter().map(|card| shapes::brief(&card.0)).collect();
        shapes::page(all, (number(given, "from").unwrap_or(0), MOST))
    }

    fn waited(&self, person: &Person, scope: &Scope, given: &Value) -> Result<Value, String> {
        let id = text(given, "id");
        let seconds = number(given, "seconds").map_or(LONGEST_WAIT, |given| given as u64);
        let until = Instant::now() + Duration::from_secs(seconds.min(LONGEST_WAIT));
        let events = self.listeners.listen();
        loop {
            let card = self.seen(person, scope, id)?;
            let left = until.saturating_duration_since(Instant::now());
            if !card.is("state", "running") || left.is_zero() {
                return Ok(shapes::whole(&card.0, (None, 3)));
            }
            let mine = |event: &Value| text(event, "id") == id;
            loop {
                let left = until.saturating_duration_since(Instant::now());
                match events.recv_timeout(left) {
                    Ok(event) if !mine(&event) => {}
                    Err(RecvTimeoutError::Disconnected) => {
                        return Err("the server is stopping; try again soon".to_string());
                    }
                    _ => break,
                }
            }
        }
    }

    fn squads_told(&self, person: &Person, scope: &Scope) -> Result<Value, String> {
        let (current, squads) = self.squad_of(person)?;
        let Some(squad) = &scope.squad else {
            return Ok(object(vec![("current", current), ("squads", squads)]));
        };
        let all = squads.as_array().unwrap_or_default().iter();
        let only = all.filter(|each| text(each, "id") == squad).cloned();
        Ok(object(vec![
            ("current", string(squad)),
            ("squads", Value::Array(only.collect())),
        ]))
    }

    fn options(&self, person: &Person) -> Value {
        let people = self.everyone(person);
        let people = people.iter().map(|known| known.value()).collect();
        let models = self.models_for(person).into_iter().map(string).collect();
        let apart = catalog::kept_apart().into_iter().map(string).collect();
        object(vec![
            ("people", Value::Array(people)),
            ("models", Value::Array(models)),
            ("onlyOnTheBoard", Value::Array(apart)),
        ])
    }

    pub(super) fn own_tool(
        &self,
        person: &Person,
        scope: &Scope,
        (name, given): (&str, &Value),
    ) -> Result<Value, String> {
        match name {
            "list_tasks" => Ok(self.tasks_listed(person, scope, given)),
            "get_task" => {
                let card = self.seen(person, scope, text(given, "id"))?;
                let count = number(given, "count").unwrap_or(ITEMS).min(MOST);
                Ok(shapes::whole(&card.0, (number(given, "before"), count)))
            }
            "wait_for_task" => self.waited(person, scope, given),
            "list_squads" => self.squads_told(person, scope),
            "get_options" => Ok(self.options(person)),
            _ => {
                let page = format!("{}/#/settings/accounts", scope.address);
                let mut told = object(vec![("page", string(page))]);
                let note = format!(
                    "Give the person this link; they connect {} there and tell you when it is done.",
                    text(given, "service")
                );
                set(&mut told, "note", string(note));
                Ok(told)
            }
        }
    }
}
