use crate::workflow::{Command, Decision, decide};
use json::Value;
use sdk::workflow::{Definition, Entry, Event, Failure, Outcome, Policy, Retry};
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;

pub(crate) const START: i64 = 1_000_000;
pub(crate) const RUN: &str = "run-1";
pub(crate) const DRAW: f64 = 0.5;

pub(crate) type Answer = Result<Value, Failure>;
type Oracle = Rc<dyn Fn(&str, u32, u32, &Value) -> Answer>;
type Children = Rc<dyn Fn(&str) -> Option<Answer>>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum External {
    Signal(String, Value),
    Cancel,
}

#[derive(Clone)]
pub(crate) struct Script {
    oracle: Oracle,
    children: Children,
    externals: Vec<External>,
    cost: i64,
}

pub(crate) fn script(oracle: impl Fn(&str, u32, u32, &Value) -> Answer + 'static) -> Script {
    Script {
        oracle: Rc::new(oracle),
        children: Rc::new(|_| None),
        externals: Vec::new(),
        cost: 0,
    }
}

pub(crate) fn echo() -> Script {
    script(|node, visit, _, _| Ok(text(&format!("{node}#{visit}"))))
}

impl Script {
    pub(crate) fn children(mut self, children: impl Fn(&str) -> Option<Answer> + 'static) -> Self {
        self.children = Rc::new(children);
        self
    }

    pub(crate) fn then(mut self, external: External) -> Self {
        self.externals.push(external);
        self
    }

    pub(crate) fn cost(mut self, cost: i64) -> Self {
        self.cost = cost;
        self
    }
}

pub(crate) struct Driver {
    pub(crate) def: Definition,
    pub(crate) history: Vec<Entry>,
    pub(crate) now: i64,
    pub(crate) cancelled: Vec<String>,
    pub(crate) calls: Vec<(String, u32, u32, String)>,
    pub(crate) decisions: Vec<Decision>,
    pub(crate) boundaries: Vec<usize>,
    script: Script,
    externals: VecDeque<External>,
}

impl Driver {
    pub(crate) fn new(def: &Definition, input: Value, script: Script) -> Driver {
        let started = Event::WorkflowStarted {
            name: def.name.clone(),
            version: def.version,
            input,
            given: None,
        };
        Driver::resume(def, vec![entry(1, START, started)], script)
    }

    pub(crate) fn resume(def: &Definition, history: Vec<Entry>, script: Script) -> Driver {
        let outside = |entry: &&Entry| {
            matches!(
                entry.event,
                Event::SignalReceived { .. } | Event::CancelRequested { .. }
            )
        };
        let seen = history.iter().filter(outside).count();
        let externals = script.externals.iter().skip(seen).cloned().collect();
        Driver {
            def: def.clone(),
            now: history.last().map_or(START, |entry| entry.at),
            history,
            cancelled: Vec::new(),
            calls: Vec::new(),
            decisions: Vec::new(),
            boundaries: Vec::new(),
            script,
            externals,
        }
    }

    pub(crate) fn push(&mut self, event: Event) {
        self.append(vec![event]);
    }

    pub(crate) fn append(&mut self, events: Vec<Event>) {
        if events.is_empty() {
            return;
        }
        for event in events {
            let seq = self.history.len() as u64 + 1;
            self.history.push(entry(seq, self.now, event));
        }
        self.boundaries.push(self.history.len());
    }

    pub(crate) fn decide(&self) -> Decision {
        decide(&self.def, RUN, &self.history, self.now).expect("the history should decide")
    }

    pub(crate) fn turn(&mut self) -> Option<Outcome> {
        let decision = self.decide();
        self.append(decision.record.clone());
        let before = self.history.len();
        let starts = decision
            .commands
            .iter()
            .filter_map(|command| self.start(command))
            .collect();
        self.append(starts);
        let results = decision
            .commands
            .iter()
            .filter_map(|command| self.result(command))
            .collect();
        self.append(results);
        let moved = self.history.len() > before;
        let outcome = decision.outcome.clone();
        self.decisions.push(decision);
        if moved { None } else { outcome }
    }

    fn start(&mut self, command: &Command) -> Option<Event> {
        match command {
            Command::RunStep(step) if !step.scheduled => Some(step.schedule(step.input.clone())),
            Command::Compensate(undo) if !undo.scheduled => Some(undo.schedule()),
            Command::ScheduleRetry(backoff) => Some(backoff.schedule(DRAW, self.now)),
            Command::StartChild(child) => Some(child.start()),
            Command::CancelChild { run } => {
                self.cancelled.push(run.clone());
                None
            }
            _ => None,
        }
    }

    fn result(&mut self, command: &Command) -> Option<Event> {
        match command {
            Command::RunStep(step) => {
                let answer =
                    (self.script.oracle)(&step.node, step.visit, step.attempt, &step.input);
                self.calls.push((
                    step.node.clone(),
                    step.visit,
                    step.attempt,
                    step.key.clone(),
                ));
                self.now += self.script.cost;
                Some(step.finish(answer))
            }
            Command::Compensate(undo) => {
                let answer =
                    (self.script.oracle)(&undo.undo, undo.visit, undo.attempt, &undo.input);
                self.calls.push((
                    undo.undo.clone(),
                    undo.visit,
                    undo.attempt,
                    undo.key.clone(),
                ));
                self.now += self.script.cost;
                Some(undo.finish(answer))
            }
            Command::StartChild(child) | Command::AwaitChild(child) => {
                (self.script.children)(&child.run).map(|answer| child.finish(answer))
            }
            _ => None,
        }
    }

    pub(crate) fn run(&mut self) -> Outcome {
        for _ in 0..10_000 {
            match self.turn() {
                None => {}
                Some(Outcome::Parked { wake, signals }) => {
                    if let Some(external) = self.externals.pop_front() {
                        self.outside(external);
                        continue;
                    }
                    match wake {
                        Some(wake) => self.now = self.now.max(wake),
                        None => return Outcome::Parked { wake, signals },
                    }
                }
                Some(done) => return done,
            }
        }
        panic!("the run did not settle in 10000 turns");
    }

    pub(crate) fn outside(&mut self, external: External) {
        match external {
            External::Signal(name, payload) => self.push(Event::SignalReceived { name, payload }),
            External::Cancel => self.push(Event::CancelRequested {
                reason: Some("asked".to_string()),
            }),
        }
    }

    pub(crate) fn events(&self) -> Vec<Event> {
        self.history
            .iter()
            .map(|entry| entry.event.clone())
            .collect()
    }

    pub(crate) fn names(&self) -> Vec<&'static str> {
        self.history
            .iter()
            .map(|entry| entry.event.name())
            .collect()
    }

    pub(crate) fn ran(&self) -> Vec<String> {
        self.calls.iter().map(|call| call.0.clone()).collect()
    }
}

pub(crate) fn entry(seq: u64, at: i64, event: Event) -> Entry {
    Entry { seq, at, event }
}

pub(crate) fn entries(events: Vec<Event>) -> Vec<Entry> {
    let numbered = events.into_iter().enumerate();
    numbered
        .map(|(index, event)| entry(index as u64 + 1, START, event))
        .collect()
}

pub(crate) fn finish(def: &Definition, input: Value, script: Script) -> (Driver, Outcome) {
    let mut driver = Driver::new(def, input, script);
    let outcome = driver.run();
    (driver, outcome)
}

pub(crate) fn replays(def: &Definition, input: Value, script: Script) -> Vec<Entry> {
    let (whole, outcome) = finish(def, input, script.clone());
    let mut cuts = vec![1];
    cuts.extend(whole.boundaries.iter().copied());
    for cut in cuts {
        let prefix = whole.history[..cut].to_vec();
        let mut again = Driver::resume(def, prefix, script.clone());
        let replayed = again.run();
        assert_eq!(
            replayed, outcome,
            "the outcome differs after a crash at entry {cut}"
        );
        assert_eq!(
            again.history, whole.history,
            "the history differs after a crash at entry {cut}"
        );
    }
    whole.history
}

pub(crate) fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

pub(crate) fn number(value: f64) -> Value {
    Value::Number(value)
}

pub(crate) fn object(fields: &[(&str, Value)]) -> Value {
    Value::Object(
        fields
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect(),
    )
}

pub(crate) fn retrying(max_attempts: u32) -> Policy {
    Policy {
        retry: Retry {
            max_attempts,
            initial: 1_000,
            factor: 2.0,
            max: 60_000,
            jitter: 0.0,
        },
        ..Policy::default()
    }
}

thread_local! {
    static APPLIED: Cell<u64> = const { Cell::new(0) };
}

pub(crate) fn count_applied() {
    APPLIED.with(|applied| applied.set(applied.get().saturating_add(1)));
}

pub(crate) fn applied() -> u64 {
    APPLIED.with(Cell::get)
}
