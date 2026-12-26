use crate::board::Board;
use crate::card::{Card, mode_for};
use crate::hubbing::LENDER;
use crate::moding;
use crate::routes::{Call, Told, refuse};
use crate::speaking;
use crate::store::write_whole;
use crate::titles;
use crate::value::{figure, list, object, set, string, text};
use cases::{AHEAD, CARD, CLOSED, DISMISSED, OPEN, Phase, SOLVED, STATE, phase};
use json::Value;
use misses::{FIELD, LOOP};
pub use source::source;
use source::spent;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use words::translate_in;

mod cases;
mod misses;
mod source;
mod telling;

const KEPT: &str = "engineer.json";
const CASES: &str = "cases";
const KNOWN: &str = "read";
const PAUSED: &str = "paused";
const LIMIT: f64 = 20.0;
const WAITING: usize = 3;
const COPIED: [&str; 5] = ["project", "model", "effort", "tiers", moding::FIELD];

#[derive(Default)]
struct Held {
    paused: bool,
    cases: Vec<Value>,
    read: Vec<String>,
}

pub struct Engineer {
    file: PathBuf,
    opened: u64,
    held: Mutex<Held>,
}

impl Held {
    fn value(&self) -> Value {
        let read = self.read.iter().map(string).collect();
        object(vec![
            (PAUSED, Value::Bool(self.paused)),
            (CASES, Value::Array(self.cases.clone())),
            (KNOWN, Value::Array(read)),
        ])
    }

    fn case(&mut self, key: &str) -> Option<&mut Value> {
        self.cases.iter_mut().find(|case| text(case, "key") == key)
    }

    fn reads(&mut self, cards: &[Card], (now, opened): (u64, u64)) {
        let missed = misses::all(cards, now);
        for miss in missed.iter().filter(|miss| !self.read.contains(&miss.id)) {
            cases::noted(&mut self.cases, miss, opened);
        }
        self.read = missed.into_iter().map(|miss| miss.id).collect();
        for case in &mut self.cases {
            let over = text(case, STATE) == OPEN && of(case, cards) == Phase::Closed;
            if over {
                set(case, STATE, string(SOLVED));
                set(case, CLOSED, figure(now));
            }
            let card = found(cards, text(case, CARD));
            if !over && cases::quiet(case, card, (now, opened)) {
                let last = case.get("last").cloned().unwrap_or(Value::Null);
                set(case, STATE, string(SOLVED));
                set(case, CLOSED, last);
                set(case, cases::FADED, Value::Bool(true));
            }
        }
        cases::trimmed(&mut self.cases);
    }

    fn full(&self, cards: &[Card], now: u64) -> bool {
        let in_phase = |wanted: Phase| {
            let all = self.cases.iter();
            all.filter(|case| of(case, cards) == wanted).count()
        };
        in_phase(Phase::Working) > 0
            || in_phase(Phase::Yours) >= WAITING
            || spent(cards, now) >= LIMIT
    }

    fn due(&self, cards: &[Card], (now, opened): (u64, u64)) -> Option<(Value, Card)> {
        if self.paused || self.full(cards, now) {
            return None;
        }
        let case = cases::next(&self.cases, opened)?;
        let mut tasks = list(case, "tasks").iter().rev();
        let from = tasks.find_map(|task| found(cards, text(task, "id")))?;
        Some((case.clone(), from.clone()))
    }
}

fn found<'a>(cards: &'a [Card], id: &str) -> Option<&'a Card> {
    cards.iter().find(|card| card.id() == id)
}

fn of(case: &Value, cards: &[Card]) -> Phase {
    phase(case, found(cards, text(case, CARD)))
}

fn fields(case: &Value, from: &Card) -> Vec<(&'static str, Value)> {
    let spoken = from.text(speaking::FIELD).to_string();
    let said = |words: &str| translate_in(&spoken, words);
    let tool = text(case, "tool");
    let title = match text(case, "kind") {
        LOOP => said(&format!("Find out why {tool} repeats")),
        _ => said(&format!("Find out why {tool} fails")),
    };
    let quoted = text(case, "why").replace("```", "'''");
    let mut fields = vec![
        ("title", string(&title)),
        (
            "description",
            string(format!("{title}\n\n```\n{quoted}\n```")),
        ),
        (titles::BY, string(titles::HAND)),
        ("taskType", string("bug")),
        ("priority", string("medium")),
        ("column", string("working")),
        ("mode", string(mode_for("working"))),
        (
            "plan",
            string(said(
                "Prove the cause, fix it with a test that failed before and wait for a person to approve it.",
            )),
        ),
        ("planState", string("accepted")),
        (FIELD, string(text(case, "key"))),
    ];
    let copied = COPIED.into_iter().filter_map(|name| {
        let value = from.0.get(name).filter(|value| **value != Value::Null)?;
        Some((name, value.clone()))
    });
    fields.extend(copied);
    fields.push((LENDER, string(from.id())));
    if !spoken.is_empty() {
        fields.push((speaking::FIELD, string(&spoken)));
    }
    fields
}

pub fn owns(card: &Card) -> bool {
    !card.text(FIELD).is_empty()
}

impl Engineer {
    pub fn open(data: &Path, opened: u64) -> Engineer {
        let file = data.join(KEPT);
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        let kept = json::parse(&kept).unwrap_or(Value::Null);
        let read = list(&kept, KNOWN).iter().filter_map(Value::as_str);
        let held = Held {
            paused: kept.get(PAUSED) == Some(&Value::Bool(true)),
            cases: list(&kept, CASES).to_vec(),
            read: read.map(str::to_string).collect(),
        };
        Engineer {
            file,
            opened,
            held: Mutex::new(held),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, held: &Held) -> Result<(), String> {
        write_whole(&self.file, &held.value().to_json())
    }
}

impl Board {
    fn engineered(&self) {
        let over = |card: &&Card| owns(card) && telling::over(card);
        let all: Vec<String> = self.flow.store.look(|cards| {
            let over = cards.iter().filter(over);
            over.map(|card| card.id().to_string()).collect()
        });
        for id in all {
            self.flow.store.change(&id, |card| {
                if telling::over(card) {
                    card.say("column", "done");
                }
            });
        }
    }

    pub(super) fn engineers(&self, now: u64) {
        self.engineered();
        let own = &self.supervising.engineer;
        let mut held = own.held();
        let due = self.flow.store.look(|cards| {
            held.reads(cards, (now, own.opened));
            held.due(cards, (now, own.opened))
        });
        let Some((case, from)) = due else {
            let _ = own.save(&held);
            return;
        };
        let known = |model: &str| self.chosen_model(model).is_ok();
        let store = &self.flow.store;
        let from = store.look(|cards| source::reviewed(&from, cards, known));
        let id = self.flow.random.uuid();
        if let Some(case) = held.case(text(&case, "key")) {
            set(case, CARD, string(&id));
            set(case, AHEAD, Value::Bool(false));
        }
        if own.save(&held).is_err() {
            return;
        }
        drop(held);
        self.flow
            .store
            .add(Card::blank(&id, fields(&case, &from)), true);
        self.flow
            .did(&id, "task propose", &[("case", text(&case, "key"))]);
        let words = telling::brief(&from, text(&case, "tool"));
        self.flow
            .speak(&id, (&words, Vec::new()), (from.text("effort"), None), 0);
    }

    pub(crate) fn engineer(&self) -> Told {
        let held = self.supervising.engineer.held();
        let now = crate::machine::now();
        let (cases, spent) = self.flow.store.look(|cards| {
            let told = |case| telling::told(case, found(cards, text(case, CARD)));
            let cases: Vec<Value> = held.cases.iter().map(told).collect();
            (cases, spent(cards, now))
        });
        Ok(object(vec![
            (PAUSED, Value::Bool(held.paused)),
            ("spent", Value::Number(spent)),
            ("limit", Value::Number(LIMIT)),
            (CASES, Value::Array(cases)),
        ]))
    }

    pub(crate) fn engineer_call(&self, call: &Call) -> Told {
        let own = &self.supervising.engineer;
        if call.route.starts_with("PUT ") {
            let Some(Value::Bool(paused)) = call.body.get(PAUSED) else {
                return Err(refuse(400, "say whether it is paused"));
            };
            let mut held = own.held();
            held.paused = *paused;
            own.save(&held)?;
            drop(held);
            return self.engineer();
        }
        let stopped = {
            let mut held = own.held();
            let case = held.case(text(&call.body, "key"));
            let case = case.ok_or_else(|| refuse(404, "no such case"))?;
            let card = text(case, CARD).to_string();
            match text(&call.body, "act") {
                "dismiss" => set(case, STATE, string(DISMISSED)),
                "start" if card.is_empty() || text(case, STATE) != OPEN => {
                    cases::reopened(case);
                    set(case, AHEAD, Value::Bool(true));
                }
                "start" => return Err(refuse(409, "this case is already being worked on")),
                _ => return Err(refuse(400, "start or dismiss the case")),
            }
            let stopped = text(case, STATE) == DISMISSED;
            own.save(&held)?;
            (stopped && !card.is_empty()).then_some(card)
        };
        match stopped {
            Some(card) => drop(self.flow.stopped(&card)),
            None => self.engineers(crate::machine::now()),
        }
        self.engineer()
    }
}

#[cfg(test)]
mod tests;
